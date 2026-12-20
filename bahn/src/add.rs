use std::path::Path;

use clap::Subcommand;
use eyre::{Context, bail};
use toml_edit::{DocumentMut, InlineTable, Item, Table, Value};

use crate::{MANIFEST_NAME, manifest, ui};

#[derive(Subcommand, Debug)]
pub enum Args {
    Path { path: String },
    Git { ssh: String, tag: String },
}

pub(crate) fn add(root: &Path, args: Args) -> eyre::Result<()> {
    let path = root.join(MANIFEST_NAME);
    let Some(dep_name) = (match args {
        Args::Path { ref path } => parse_dep_name_from_path(path),
        Args::Git { ref ssh, tag: _ } => parse_dep_name_from_ssh(ssh),
    }) else {
        bail!("could not parse dependency name");
    };
    let source = std::fs::read_to_string(&path).context("could not read bahn.toml")?;
    let updated = update_manifest(&source, &args, &dep_name)?;
    std::fs::write(&path, updated).context("could not write bahn.toml")?;
    ui::success(&format!("added dependency `{}` to bahn.toml", dep_name));
    Ok(())
}

fn parse_dep_name_from_path(path: &str) -> Option<String> {
    let path = Path::new(path);
    let basename = path.file_name()?;
    basename.to_str().map(|s| s.to_string())
}

fn parse_dep_name_from_ssh(ssh: &str) -> Option<String> {
    let ssh_with_no_suffix = ssh.trim_suffix(".git");
    if let Some((_, b)) = ssh_with_no_suffix.split_once("/") {
        Some(b.to_string())
    } else {
        None
    }
}

fn update_manifest(source: &str, args: &Args, dep_name: &str) -> eyre::Result<String> {
    let mut dep_name_chars = dep_name.chars();

    if !dep_name_chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase())
        || !dep_name_chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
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

    if dependencies.contains_key(dep_name) {
        bail!(
            "dependency `{}` already exists; use --replace to update it",
            dep_name
        );
    }

    let mut entry = InlineTable::new();

    match args {
        Args::Path { path } => {
            if path.trim().is_empty() {
                bail!("dependency path must not be empty");
            }
            entry.insert("path", Value::from(path.as_str()));
        }
        Args::Git { ssh, tag } => {
            if ssh.trim().is_empty() {
                bail!("Git URL must not be empty");
            }
            entry.insert("git", Value::from(ssh.as_str()));
            let (key, reference) = ("tag", tag);
            if reference.trim().is_empty() {
                bail!("Git reference must not be empty");
            }
            entry.insert(key, Value::from(reference.as_str()));
        }
    }
    entry.fmt();
    dependencies.insert(dep_name, Item::Value(Value::InlineTable(entry)));
    let updated = doc.to_string();
    let _: manifest::BahnManifest = toml::from_str(&updated).context("invalid bahn.toml")?;
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn adds_git_dependency_preserving_comments_and_other_settings() {
        let source = "# project\n[package]\nname = 'app' # keep\nversion = '0.1.0'\n\n[dependencies]\n# local\nstd = { path = '../std' }\n\n[custom]\nsetting = true\n";
        let updated = update_manifest(
            source,
            &Args::Git {
                ssh: "git@github.com:benjaminjellis/http.git".into(),
                tag: "0.0.3".into(),
            },
            "http",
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
                git: "git@github.com:benjaminjellis/http.git".into(),
                reference: manifest::GitReference::Tag("0.0.3".into()),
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
    fn test_parse_dep_name_from_ssh() {
        let ssh = String::from("git@github.com:benjaminjellis/mond.git");
        let expected_dep_name = "mond";
        let dep_name = parse_dep_name_from_ssh(&ssh);
        assert_eq!(Some(expected_dep_name.to_string()), dep_name)
    }
}
