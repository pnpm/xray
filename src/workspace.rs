//! Discover installed workspace importer locations, including separate lockfiles.
use anyhow::{Context, Result};
use globset::GlobBuilder;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;
use yaml_rust2::{Yaml, YamlLoader};

/// The root, every project listed in the root lockfile, and every package matched
/// by the workspace `packages` globs. Both sources are read: with
/// `sharedWorkspaceLockfile: false` the root lockfile lists only the root, and
/// each member records itself in its own lockfile.
pub fn projects(root: &Path) -> Result<Vec<PathBuf>> {
    let root = root.canonicalize()?;
    let mut projects = BTreeSet::from([root.clone()]);
    let mut has_locked_projects = false;
    let lockfile = root.join("pnpm-lock.yaml");
    if lockfile.is_file() {
        let raw = std::fs::read_to_string(&lockfile)
            .with_context(|| format!("reading {}", lockfile.display()))?;
        let documents = YamlLoader::load_from_str(&raw)
            .with_context(|| format!("parsing {}", lockfile.display()))?;
        if let Some(locked_projects) = lockfile_projects(&raw, &documents) {
            has_locked_projects = true;
            for relative in locked_projects.keys().filter_map(Yaml::as_str) {
                if let Ok(project) = root.join(relative).canonicalize() {
                    if project.starts_with(&root) {
                        projects.insert(project);
                    }
                }
            }
        }
    }
    let config = root.join("pnpm-workspace.yaml");
    if !config.is_file() {
        return Ok(projects.into_iter().collect());
    }
    let raw = std::fs::read_to_string(&config)
        .with_context(|| format!("reading {}", config.display()))?;
    let documents =
        YamlLoader::load_from_str(&raw).with_context(|| format!("parsing {}", config.display()))?;
    let configured = documents.first().map(|document| &document["packages"]);
    let default = vec![Yaml::String("**".into())];
    let patterns = match configured {
        // A lockfile already names the projects of an implicit workspace.
        None | Some(Yaml::Null | Yaml::BadValue) if has_locked_projects => {
            return Ok(projects.into_iter().collect())
        }
        None | Some(Yaml::Null | Yaml::BadValue) => &default,
        Some(value) => value.as_vec().context("workspace packages must be an array")?,
    };
    let mut included = Vec::new();
    let mut excluded = Vec::new();
    for pattern in patterns {
        let pattern = pattern.as_str().context("workspace package patterns must be strings")?;
        let (negative, pattern) =
            pattern.strip_prefix('!').map_or((false, pattern), |pattern| (true, pattern));
        let pattern = pattern.strip_prefix("./").unwrap_or(pattern).trim_end_matches('/');
        let matcher = GlobBuilder::new(pattern)
            .literal_separator(true)
            .backslash_escape(false)
            .build()
            .with_context(|| format!("invalid workspace pattern {pattern}"))?
            .compile_matcher();
        if negative {
            excluded.push(matcher);
        } else {
            included.push(matcher);
        }
    }
    for entry in WalkDir::new(&root).follow_links(false).into_iter().filter_entry(|entry| {
        !matches!(entry.file_name().to_str(), Some("node_modules" | ".git" | "bower_components"))
    }) {
        let entry =
            entry.with_context(|| format!("discovering workspace under {}", root.display()))?;
        if entry.file_name() != "package.json" || !entry.path().is_file() {
            continue;
        }
        let Some(directory) = entry.path().parent() else { continue };
        let relative = directory.strip_prefix(&root)?;
        if included.iter().any(|pattern| pattern.is_match(relative))
            && !excluded.iter().any(|pattern| pattern.is_match(relative))
        {
            projects.insert(directory.to_path_buf());
        }
    }
    Ok(projects.into_iter().collect())
}

/// The project entries of the main lockfile document: `importers` in lockfile
/// 9.0, `projects` in format 13.
///
/// A file that opens with `---` starts with the document that pins pnpm and its
/// config dependencies, and the main document follows it, as pnpm reads it.
fn lockfile_projects<'a>(raw: &str, documents: &'a [Yaml]) -> Option<&'a yaml_rust2::yaml::Hash> {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let has_boot_document = raw
        .strip_prefix("---")
        .is_some_and(|rest| rest.starts_with('\n') || rest.starts_with("\r\n"));
    let main = documents.get(usize::from(has_boot_document))?;
    main["importers"].as_hash().or_else(|| main["projects"].as_hash())
}

#[cfg(test)]
mod tests;
