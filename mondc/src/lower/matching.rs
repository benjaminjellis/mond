use super::*;

impl Lowerer {
    pub(super) fn lower_match(
        &mut self,
        file_id: usize,
        items: &[SExpr],
        span: Range<usize>,
    ) -> Option<Expr> {
        let Some(with) = items
            .iter()
            .position(|item| matches!(item, SExpr::Atom(t) if t.kind == TokenKind::With))
        else {
            self.error(
                Diagnostic::error()
                    .with_message("match requires `with` after the targets")
                    .with_labels(vec![Label::primary(file_id, span)])
                    .with_notes(vec![
                        "syntax: (match target ... with pattern ... -> result ...)".into(),
                    ]),
            );
            return None;
        };
        if with == 1 || with + 1 == items.len() {
            self.error(
                Diagnostic::error()
                    .with_message("match requires at least one target and one arm")
                    .with_labels(vec![Label::primary(file_id, items[with].span())]),
            );
            return None;
        }
        let n_targets = with - 1;

        // Parse targets.
        let mut targets = Vec::with_capacity(n_targets);
        for i in 0..n_targets {
            targets.push(self.lower_expr(file_id, &items[1 + i])?);
        }

        // Parse arms. cursor starts just after the targets.
        let mut cursor = with + 1;
        let mut arms = Vec::new();

        while cursor < items.len() {
            let mut arm_patterns = Vec::with_capacity(n_targets);

            for _i in 0..n_targets {
                if cursor >= items.len()
                    || matches!(&items[cursor], SExpr::Atom(t) if matches!(t.kind, TokenKind::ThinArrow | TokenKind::If))
                {
                    self.error(
                        Diagnostic::error()
                            .with_message("incomplete match arm: missing pattern")
                            .with_labels(vec![Label::primary(file_id, span.clone())]),
                    );
                    return None;
                }

                let pat = self.lower_pattern(file_id, &items[cursor])?;
                cursor += 1;

                arm_patterns.push(pat);
            }

            if items
                .get(cursor)
                .is_some_and(|item| self.is_pipe_separator(file_id, item))
            {
                self.error(
                    Diagnostic::error()
                        .with_message("use `(| pattern pattern ...)` for alternatives")
                        .with_labels(vec![Label::primary(file_id, items[cursor].span())]),
                );
                return None;
            }

            // Optional guard: `... if <guard-expr> -> ...`
            let guard = match items.get(cursor) {
                Some(SExpr::Atom(token)) if matches!(token.kind, TokenKind::If) => {
                    let if_span = token.span.clone();
                    cursor += 1;
                    let Some(guard_sexpr) = items.get(cursor).filter(
                        |item| !matches!(item, SExpr::Atom(t) if t.kind == TokenKind::ThinArrow),
                    ) else {
                        self.error(
                            Diagnostic::error()
                                .with_message("missing guard expression after `if` in match arm")
                                .with_labels(vec![Label::primary(file_id, if_span)]),
                        );
                        return None;
                    };
                    let guard = self.lower_expr(file_id, guard_sexpr)?;
                    cursor += 1;
                    Some(guard)
                }
                _ => None,
            };

            // Expect and consume '->'.
            match items.get(cursor) {
                Some(SExpr::Atom(token)) if matches!(token.kind, TokenKind::ThinArrow) => {
                    cursor += 1;
                }
                _ => {
                    self.error(
                        Diagnostic::error()
                            .with_message(
                                "match arms must use '->' to separate the pattern and result",
                            )
                            .with_notes(vec![format!("each arm must have exactly {n_targets} pattern(s), one for each target")])
                            .with_labels(vec![Label::primary(
                                file_id,
                                items.get(cursor).map(SExpr::span).unwrap_or_else(|| span.clone()),
                            )]),
                    );
                    return None;
                }
            }

            // Expect the result expression.
            let result_sexpr = match items.get(cursor) {
                Some(s) => s,
                None => {
                    self.error(
                        Diagnostic::error()
                            .with_message("missing result expression after '->'")
                            .with_labels(vec![Label::primary(file_id, span.clone())]),
                    );
                    return None;
                }
            };
            let body = self.lower_expr(file_id, result_sexpr)?;
            cursor += 1;

            // Check for the common mistake of writing multiple expressions in a match arm
            // without `do`. The next item is a Round (call expression) but there's no `->`
            // n_targets positions after it, meaning it can't be a pattern-arrow pair.
            if let Some(next) = items.get(cursor)
                && matches!(next, SExpr::Round(..))
            {
                let next_has_arrow = self.looks_like_match_arm_start(items, cursor, n_targets);
                if !next_has_arrow {
                    self.error(
                        Diagnostic::error()
                            .with_message(
                                "match arm has multiple expressions — use `do` to sequence them",
                            )
                            .with_labels(vec![Label::primary(file_id, next.span())])
                            .with_notes(vec![
                                "help: wrap the expressions in `do`: `pat -> (do expr1 expr2 ...)`"
                                    .to_string(),
                            ]),
                    );
                    return None;
                }
            }

            arms.push(MatchArm {
                patterns: arm_patterns,
                guard,
                body,
            });
        }

        Some(Expr::Match {
            targets,
            arms,
            span,
        })
    }

    pub(super) fn is_pipe_separator(&self, file_id: usize, sexpr: &SExpr) -> bool {
        let SExpr::Atom(token) = sexpr else {
            return false;
        };
        matches!(token.kind, TokenKind::Operator)
            && self.source_at(file_id, token.span.clone()) == "|"
    }

    fn looks_like_match_arm_start(&self, items: &[SExpr], cursor: usize, n_targets: usize) -> bool {
        let mut idx = cursor + n_targets;
        if matches!(
            items.get(idx),
            Some(SExpr::Atom(token)) if matches!(token.kind, TokenKind::If)
        ) {
            idx += 1;
            if idx >= items.len() {
                return false;
            }
            idx += 1;
        }

        matches!(
            items.get(idx),
            Some(SExpr::Atom(token)) if matches!(token.kind, TokenKind::ThinArrow)
        )
    }

    pub(super) fn lower_pattern(&mut self, file_id: usize, sexpr: &SExpr) -> Option<Pattern> {
        match sexpr {
            SExpr::Atom(token) => {
                let text = self.source_at(file_id, token.span.clone());
                let span = token.span.clone();

                match &token.kind {
                    // Handle "_" -> Pattern::Any
                    TokenKind::Ident if text == "_" => Some(Pattern::Any(span)),

                    // Capitalised identifier -> nullary constructor (e.g. None, True variant)
                    TokenKind::Ident if text.starts_with(|c: char| c.is_uppercase()) => {
                        Some(Pattern::Constructor(text.to_string(), vec![], None, span))
                    }

                    // Qualified constructor in pattern (e.g. option/None)
                    TokenKind::QualifiedIdent((module, constructor))
                        if constructor.starts_with(|c: char| c.is_uppercase()) =>
                    {
                        Some(Pattern::Constructor(
                            format!("{module}/{constructor}"),
                            vec![],
                            None,
                            span,
                        ))
                    }

                    // Lower-case identifier -> Pattern::Variable binding
                    TokenKind::Ident => Some(Pattern::Variable(text.to_string(), span)),

                    // Handle literals
                    TokenKind::Int(v) => Some(Pattern::Literal(Literal::Int(*v), span)),
                    TokenKind::Float(v) => Some(Pattern::Literal(Literal::Float(*v), span)),
                    TokenKind::Bool(v) => Some(Pattern::Literal(Literal::Bool(*v), span)),
                    TokenKind::String => {
                        let raw = self.source_at(file_id, token.span.clone());
                        let s = raw[1..raw.len() - 1].to_string();
                        Some(Pattern::Literal(Literal::String(s), span))
                    }

                    TokenKind::Operator if text == ".." => {
                        self.error(
                            Diagnostic::error()
                                .with_code("E005")
                                .with_message("`..` is only allowed at the end of a positional constructor pattern")
                                .with_labels(vec![Label::primary(file_id, span)]),
                        );
                        None
                    }

                    TokenKind::QualifiedIdent(_) => {
                        self.error(
                            Diagnostic::error()
                                .with_code("E005")
                                .with_message("invalid pattern")
                                .with_labels(vec![Label::primary(file_id, span).with_message(
                                    "qualified patterns must reference constructors like `option/Some`",
                                )]),
                        );
                        None
                    }

                    _ => {
                        self.error(
                            Diagnostic::error()
                                .with_code("E005")
                                .with_message("invalid pattern")
                                .with_labels(vec![Label::primary(file_id, span).with_message(
                                    format!(
                                        "found {:?}, expected identifier, literal, or '_'",
                                        token.kind
                                    ),
                                )]),
                        );
                        None
                    }
                }
            }

            SExpr::Round(items, span) => {
                if let [head, alternatives @ ..] = items.as_slice()
                    && self.is_pipe_separator(file_id, head)
                {
                    if alternatives.len() < 2 {
                        self.error(
                            Diagnostic::error()
                                .with_message("an or-pattern needs at least two alternatives")
                                .with_labels(vec![Label::primary(file_id, span.clone())]),
                        );
                        return None;
                    }
                    let patterns = alternatives
                        .iter()
                        .map(|item| self.lower_pattern(file_id, item))
                        .collect::<Option<Vec<_>>>()?;
                    if patterns.iter().any(pattern_binds_name) {
                        self.error(
                            Diagnostic::error()
                                .with_message("or-pattern alternatives cannot bind names")
                                .with_labels(vec![Label::primary(file_id, span.clone())]),
                        );
                        return None;
                    }
                    return Some(Pattern::Or(patterns, span.clone()));
                }
                if let [SExpr::Atom(token), rest @ ..] = items.as_slice() {
                    let name = match &token.kind {
                        TokenKind::Ident => self.source_at(file_id, token.span.clone()).to_string(),
                        TokenKind::QualifiedIdent((module, constructor)) => {
                            format!("{module}/{constructor}")
                        }
                        _ => {
                            self.error(
                                Diagnostic::error()
                                    .with_code("E005")
                                    .with_message("invalid constructor pattern")
                                    .with_labels(vec![
                                        Label::primary(file_id, span.clone()).with_message(
                                            "expected (ConstructorName <pattern>...)",
                                        ),
                                    ]),
                            );
                            return None;
                        }
                    };
                    let is_record_pattern = !rest.is_empty()
                        && rest.iter().step_by(2).all(|item| {
                            matches!(item, SExpr::Atom(t) if matches!(t.kind, TokenKind::NamedField(_)))
                        });

                    if is_record_pattern {
                        if rest.len() % 2 != 0 {
                            self.error(
                                Diagnostic::error()
                                    .with_code("E005")
                                    .with_message("invalid record pattern")
                                    .with_labels(vec![
                                        Label::primary(file_id, span.clone())
                                            .with_message("expected `:field pattern` pairs"),
                                    ]),
                            );
                            return None;
                        }

                        let mut fields = Vec::new();
                        let mut cursor = 0;
                        while cursor < rest.len() {
                            let (field_name, field_span) = match &rest[cursor] {
                                SExpr::Atom(t) => match &t.kind {
                                    TokenKind::NamedField(field) => (field.clone(), t.span.clone()),
                                    _ => unreachable!("validated record field token"),
                                },
                                _ => unreachable!("validated record field token"),
                            };
                            let pat = self.lower_pattern(file_id, &rest[cursor + 1])?;
                            fields.push((field_name, pat, field_span));
                            cursor += 2;
                        }

                        return Some(Pattern::Record {
                            name,
                            fields,
                            span: span.clone(),
                        });
                    }

                    let mut lowered_args = Vec::new();
                    let mut rest_span = None;
                    for (index, arg) in rest.iter().enumerate() {
                        if matches!(arg, SExpr::Atom(t) if matches!(t.kind, TokenKind::Operator)
                            && self.source_at(file_id, t.span.clone()) == "..")
                        {
                            if index + 1 != rest.len() {
                                self.error(Diagnostic::error().with_code("E005")
                                    .with_message("`..` must appear once, at the end of a constructor pattern")
                                    .with_labels(vec![Label::primary(file_id, arg.span())]));
                                return None;
                            }
                            rest_span = Some(arg.span());
                        } else {
                            lowered_args.push(self.lower_pattern(file_id, arg)?);
                        }
                    }

                    return Some(Pattern::Constructor(
                        name,
                        lowered_args,
                        rest_span,
                        span.clone(),
                    ));
                }

                self.error(
                    Diagnostic::error()
                        .with_code("E005")
                        .with_message("invalid constructor pattern")
                        .with_labels(vec![
                            Label::primary(file_id, span.clone())
                                .with_message("expected (ConstructorName <pattern>...)"),
                        ]),
                );
                None
            }

            // List patterns:
            // - `[]`            => empty list
            // - `[h | t]`       => cons
            // - `[a b c]`       => sugar for `[a | [b | [c | []]]]`
            // - `[a b | tail]`  => sugar for `[a | [b | tail]]`
            SExpr::Square(items, span) => {
                let (heads, tail) = self.split_list_tail(file_id, items, span.clone())?;
                let mut pattern = match tail {
                    Some(tail) => self.lower_pattern(file_id, tail)?,
                    None => Pattern::EmptyList(span.clone()),
                };
                for head in heads.iter().rev() {
                    let head = self.lower_pattern(file_id, head)?;
                    pattern = Pattern::Cons(Box::new(head), Box::new(pattern), span.clone());
                }
                Some(pattern)
            }

            other => {
                let span = other.span();
                self.error(
                    Diagnostic::error()
                        .with_code("E005")
                        .with_message("unsupported pattern structure")
                        .with_labels(vec![
                            Label::primary(file_id, span)
                                .with_message("this structure cannot be used as a pattern"),
                        ])
                        .with_notes(vec![
                            "hint: patterns only support atoms and constructor lists".into(),
                        ]),
                );
                None
            }
        }
    }
}

fn pattern_binds_name(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Variable(..) => true,
        Pattern::Constructor(_, args, _, _) | Pattern::Or(args, _) => {
            args.iter().any(pattern_binds_name)
        }
        Pattern::Cons(head, tail, _) => pattern_binds_name(head) || pattern_binds_name(tail),
        Pattern::Record { fields, .. } => fields.iter().any(|(_, pat, _)| pattern_binds_name(pat)),
        Pattern::Any(_) | Pattern::Literal(..) | Pattern::EmptyList(_) => false,
    }
}
