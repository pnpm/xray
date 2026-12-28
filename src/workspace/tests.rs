use super::projects;

#[test]
fn falls_back_to_package_patterns_with_separate_lockfiles() {
    let root = tempfile::tempdir().unwrap();
    for directory in [
        "packages/app",
        "packages/excluded",
        "packages/app/fixture",
        "unrelated",
        "node_modules/vendor",
    ] {
        let path = root.path().join(directory);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("package.json"), "{}").unwrap();
    }
    std::fs::write(
        root.path().join("pnpm-workspace.yaml"),
        "packages:\n  - 'packages/*'\n  - '!packages/excluded'\nsharedWorkspaceLockfile: false\n",
    )
    .unwrap();
    assert_eq!(
        projects(root.path()).unwrap(),
        vec![
            root.path().canonicalize().unwrap(),
            root.path().join("packages/app").canonicalize().unwrap()
        ],
    );
}

#[test]
fn globstar_and_braces_include_the_expected_projects() {
    let root = tempfile::tempdir().unwrap();
    for directory in ["packages/deep/app", "tools/task", "examples/ignored"] {
        let path = root.path().join(directory);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("package.json"), "{}").unwrap();
    }
    std::fs::write(root.path().join("pnpm-workspace.yaml"), "packages: ['{packages,tools}/**']\n")
        .unwrap();
    let found = projects(root.path()).unwrap();
    assert_eq!(found.len(), 3);
    assert!(found.contains(&root.path().join("packages/deep/app").canonicalize().unwrap()));
    assert!(found.contains(&root.path().join("tools/task").canonicalize().unwrap()));
}

#[test]
fn keeps_workspace_members_when_the_root_lockfile_lists_only_the_root() {
    let root = tempfile::tempdir().unwrap();
    let lockfile = "lockfileVersion: '9.0'\nimporters:\n  .: {}\n";
    for directory in ["packages/app", "packages/lib", "unrelated"] {
        let path = root.path().join(directory);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("package.json"), "{}").unwrap();
        std::fs::write(path.join("pnpm-lock.yaml"), lockfile).unwrap();
    }
    std::fs::write(root.path().join("package.json"), "{}").unwrap();
    std::fs::write(root.path().join("pnpm-lock.yaml"), lockfile).unwrap();
    std::fs::write(
        root.path().join("pnpm-workspace.yaml"),
        "packages:\n  - 'packages/*'\nsharedWorkspaceLockfile: false\n",
    )
    .unwrap();
    assert_eq!(
        projects(root.path()).unwrap(),
        vec![
            root.path().canonicalize().unwrap(),
            root.path().join("packages/app").canonicalize().unwrap(),
            root.path().join("packages/lib").canonicalize().unwrap(),
        ],
    );
}

#[test]
fn unions_lockfile_importers_with_workspace_patterns() {
    let root = tempfile::tempdir().unwrap();
    for directory in ["packages/app", "tools/script", "fixtures/sample"] {
        let path = root.path().join(directory);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("package.json"), "{}").unwrap();
    }
    std::fs::write(
        root.path().join("pnpm-lock.yaml"),
        "lockfileVersion: '9.0'\nimporters:\n  .: {}\n  tools/script: {}\n",
    )
    .unwrap();
    std::fs::write(root.path().join("pnpm-workspace.yaml"), "packages: ['packages/*']\n").unwrap();
    let found = projects(root.path()).unwrap();
    assert_eq!(found.len(), 3);
    assert!(found.contains(&root.path().join("packages/app").canonicalize().unwrap()));
    assert!(found.contains(&root.path().join("tools/script").canonicalize().unwrap()));
}

#[test]
fn lockfile_importers_suffice_when_the_workspace_has_no_package_patterns() {
    let root = tempfile::tempdir().unwrap();
    for directory in ["tools/script", "fixtures/sample"] {
        let path = root.path().join(directory);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("package.json"), "{}").unwrap();
    }
    std::fs::write(
        root.path().join("pnpm-lock.yaml"),
        "lockfileVersion: '9.0'\nimporters:\n  .: {}\n  tools/script: {}\n",
    )
    .unwrap();
    std::fs::write(root.path().join("pnpm-workspace.yaml"), "catalog: {}\n").unwrap();
    assert_eq!(
        projects(root.path()).unwrap(),
        vec![
            root.path().canonicalize().unwrap(),
            root.path().join("tools/script").canonicalize().unwrap(),
        ],
    );
}

#[test]
fn v13_lockfile_projects_suffice_when_the_workspace_has_no_package_patterns() {
    let root = tempfile::tempdir().unwrap();
    for directory in ["tools/script", "fixtures/sample"] {
        let path = root.path().join(directory);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("package.json"), "{}").unwrap();
    }
    std::fs::write(
        root.path().join("pnpm-lock.yaml"),
        r#"{
	"lockfileVersion": "13.0",
	"projects": {
		".": {},
		"tools/script": {},
	},
	"packages": {},
}"#,
    )
    .unwrap();
    std::fs::write(root.path().join("pnpm-workspace.yaml"), "catalog: {}\n").unwrap();
    assert_eq!(
        projects(root.path()).unwrap(),
        vec![
            root.path().canonicalize().unwrap(),
            root.path().join("tools/script").canonicalize().unwrap()
        ],
    );
}

/// The layout the fixture lockfiles describe, with an `unrelated` package that
/// only a `**` scan would find.
fn format_13_workspace(lockfile: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    for directory in ["packages/app", "tools/script", "unrelated"] {
        let path = root.path().join(directory);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("package.json"), "{}").unwrap();
    }
    std::fs::write(root.path().join("package.json"), "{}").unwrap();
    std::fs::write(root.path().join("pnpm-lock.yaml"), lockfile).unwrap();
    std::fs::write(root.path().join("pnpm-workspace.yaml"), "lockfile:\n  format: v13\n").unwrap();
    root
}

fn expected_format_13_projects(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    ["", "packages/app", "tools/script"]
        .into_iter()
        .map(|directory| root.join(directory).canonicalize().unwrap())
        .collect()
}

#[test]
fn reads_projects_from_a_format_13_lockfile() {
    let root = format_13_workspace(include_str!("fixtures/format-13.yaml"));
    assert_eq!(projects(root.path()).unwrap(), expected_format_13_projects(root.path()));
}

#[test]
fn reads_projects_from_the_main_document_after_a_boot_document() {
    let root = format_13_workspace(include_str!("fixtures/format-13-with-boot-document.yaml"));
    assert_eq!(projects(root.path()).unwrap(), expected_format_13_projects(root.path()));
}

#[test]
fn reads_importers_from_the_main_document_after_a_boot_document() {
    let root = format_13_workspace(
        "---\nlockfileVersion: '9.0'\nimporters:\n  .:\n    configDependencies: {}\n\
         ---\nlockfileVersion: '9.0'\nimporters:\n  .: {}\n  packages/app: {}\n  tools/script: {}\n",
    );
    assert_eq!(projects(root.path()).unwrap(), expected_format_13_projects(root.path()));
}

#[test]
fn reads_projects_from_a_format_13_lockfile_with_crlf_line_endings() {
    let lockfile = include_str!("fixtures/format-13-with-boot-document.yaml")
        .replace("\r\n", "\n")
        .replace('\n', "\r\n");
    let root = format_13_workspace(&lockfile);
    assert_eq!(projects(root.path()).unwrap(), expected_format_13_projects(root.path()));
}

#[test]
fn reads_importers_from_a_single_document_that_opens_with_a_marker() {
    let root = format_13_workspace(
        "---\nlockfileVersion: '9.0'\nimporters:\n  .: {}\n  packages/app: {}\n  tools/script: {}\n",
    );
    assert_eq!(projects(root.path()).unwrap(), expected_format_13_projects(root.path()));
}

/// pnpm closes the boot document with a separator even when it has no main
/// document to write after it.
#[test]
fn does_not_scan_for_packages_when_the_main_document_is_empty() {
    let boot = "---\nlockfileVersion: '9.0'\nimporters:\n  .:\n    configDependencies: {}\n";
    for lockfile in [boot.to_string(), format!("{boot}\n---"), format!("{boot}\n---\n")] {
        let root = format_13_workspace(&lockfile);
        assert_eq!(
            projects(root.path()).unwrap(),
            vec![root.path().canonicalize().unwrap()],
            "{lockfile:?}",
        );
    }
}
