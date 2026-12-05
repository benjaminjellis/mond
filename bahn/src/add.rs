use std::path::Path;

use clap::Args as ClapArgs;
use eyre::{Context, bail};
use toml_edit::{DocumentMut, InlineTable, Item, Table, Value};

use crate::{MANIFEST_NAME, manifest, ui};

#[derive(ClapArgs, Debug)]
#[command(group(clap::ArgGroup::new("source").required(true).args(["git", "path"])))]
#[command(group(clap::ArgGroup::new("reference").args(["tag", "branch", "rev"])))]
pub(crate) struct Args {
    /// Dependency name used in imports
    name: String,
    /// Git repository URL
    #[arg(long, requires = "reference")]
    git: Option<String>,
    /// Local package directory, relative to the current project
    #[arg(long, conflicts_with = "reference")]
    path: Option<String>,
    /// Git release tag
    #[arg(long, requires = "git")]
    tag: Option<String>,
    /// Git branch
    #[arg(long, requires = "git")]
    branch: Option<String>,
    /// Git commit revision
    #[arg(long, requires = "git")]
    rev: Option<String>,
    /// Replace an existing dependency with this name
    #[arg(long)]
    replace: bool,
}

pub(crate) fn add(root: &Path, args: Args) -> eyre::Result<()> {
    let path = root.join(MANIFEST_NAME);
    let source = std::fs::read_to_string(&path).context("could not read bahn.toml")?;
    let updated = update_manifest(&source, &args)?;
    std::fs::write(&path, updated).context("could not write bahn.toml")?;
    ui::success(&format!("added dependency `{}` to bahn.toml", args.name));
    Ok(())
}

fn update_manifest(source: &str, args: &Args) -> eyre::Result<String> {
    let mut chars = args.name.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_lowercase())
        || !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        bail!(
            "dependency name must start with a lowercase letter and contain only lowercase letters, digits, or underscores"
        );
    }
    let mut doc: DocumentMut = source.parse().context("could not parse bahn.toml")?;
    if !doc.contains_key("dependencies") {
        doc["dependencies"] = Item::Table(Table::new());
    }
    let dependencies = doc["dependencies"]
        .as_table_like_mut()
        .ok_or_else(|| eyre::eyre!("dependencies must be a TOML table"))?;
    if dependencies.contains_key(&args.name) && !args.replace {
        bail!(
            "dependency `{}` already exists; use --replace to update it",
            args.name
        );
    }
    let mut entry = InlineTable::new();
    if let Some(path) = &args.path {
        if path.trim().is_empty() {
            bail!("dependency path must not be empty");
        }
        entry.insert("path", Value::from(path.as_str()));
    } else if let Some(git) = &args.git {
        if git.trim().is_empty() {
            bail!("Git URL must not be empty");
        }
        entry.insert("git", Value::from(git.as_str()));
        let (key, reference) = if let Some(tag) = &args.tag {
            ("tag", tag)
        } else if let Some(branch) = &args.branch {
            ("branch", branch)
        } else if let Some(rev) = &args.rev {
            ("rev", rev)
        } else {
            bail!("Git dependencies require --tag, --branch, or --rev");
        };
        if reference.trim().is_empty() {
            bail!("Git reference must not be empty");
        }
        entry.insert(key, Value::from(reference.as_str()));
    } else {
        bail!("provide --git or --path");
    }
    entry.fmt();
    dependencies.insert(&args.name, Item::Value(Value::InlineTable(entry)));
    let updated = doc.to_string();
    let _: manifest::BahnManifest = toml::from_str(&updated).context("invalid bahn.toml")?;
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn args(flags: &[&str]) -> Args {
        let cli =
            crate::Cli::try_parse_from(["bahn", "add"].into_iter().chain(flags.iter().copied()))
                .expect("valid CLI");
        let crate::Commands::Add(args) = cli.command else {
            panic!("expected add")
        };
        args
    }

    #[test]
    fn adds_git_dependency_preserving_comments_and_other_settings() {
        let source = "# project\n[package]\nname = 'app' # keep\nversion = '0.1.0'\n\n[dependencies]\n# local\nstd = { path = '../std' }\n\n[custom]\nsetting = true\n";
        let updated = update_manifest(
            source,
            &args(&[
                "http",
                "--git",
                "https://github.com/benjaminjellis/http.git",
                "--tag",
                "0.0.3",
            ]),
        )
        .unwrap();
        assert!(updated.contains("# project"));
        assert!(updated.contains("name = 'app' # keep"));
        assert!(updated.contains("# local\nstd = { path = '../std' }"));
        assert!(updated.contains("[custom]\nsetting = true"));
        let parsed: manifest::BahnManifest = toml::from_str(&updated).unwrap();
        assert_eq!(
            parsed.dependencies["http"],
            manifest::DependencySpec::Git {
                git: "https://github.com/benjaminjellis/http.git".into(),
                reference: manifest::GitReference::Tag("0.0.3".into()),
            }
        );
    }

    #[test]
    fn adds_path_and_requires_explicit_replacement() {
        let source = "[package]\nname = 'app'\nversion = '0.1.0'\n";
        let updated = update_manifest(source, &args(&["jupiter", "--path", "../jupiter"])).unwrap();
        assert!(update_manifest(&updated, &args(&["jupiter", "--path", "../other"])).is_err());
        let replaced = update_manifest(
            &updated,
            &args(&["jupiter", "--path", "../other", "--replace"]),
        )
        .unwrap();
        let parsed: manifest::BahnManifest = toml::from_str(&replaced).unwrap();
        assert_eq!(
            parsed.dependencies["jupiter"],
            manifest::DependencySpec::Path {
                path: "../other".into()
            }
        );
    }

    #[test]
    fn rejects_invalid_cli_combinations() {
        for flags in [
            vec!["http"],
            vec!["http", "--git", "repo"],
            vec!["http", "--path", "../http", "--tag", "1"],
            vec!["http", "--git", "repo", "--tag", "1", "--path", "../http"],
            vec!["http", "--git", "repo", "--tag", "1", "--branch", "main"],
        ] {
            assert!(
                crate::Cli::try_parse_from(["bahn", "add"].into_iter().chain(flags.clone()))
                    .is_err(),
                "accepted {flags:?}"
            );
        }
    }

    #[test]
    fn supports_branch_and_revision_and_rejects_invalid_values() {
        let source = "[package]\nname = 'app'\nversion = '0.1.0'\n";
        for flag in ["--branch", "--rev"] {
            assert!(
                update_manifest(source, &args(&["http", "--git", "repo", flag, "abc"])).is_ok()
            );
        }
        for flags in [
            vec!["../bad", "--path", "x"],
            vec!["http", "--path", ""],
            vec!["http", "--git", "repo", "--tag", ""],
        ] {
            assert!(update_manifest(source, &args(&flags)).is_err());
        }
    }
}
