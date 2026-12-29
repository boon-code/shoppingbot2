use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

macro_rules! GIT_ENV {
    () => {
        "GIT_BUILD_INFO_CMD"
    };
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let cmd = option_env!(GIT_ENV!()).unwrap_or("git");
    let output = Command::new(cmd)
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn git_path(root: &Path, path: &str) -> Option<PathBuf> {
    let path = git(root, &["rev-parse", "--git-path", path])?;
    let path = PathBuf::from(path);

    Some(if path.is_absolute() {
        path
    } else {
        root.join(path)
    })
}

fn version_details(hash: &Option<String>, branch: &Option<String>, status: &str) -> String {
    let mut details = Vec::new();

    if let Some(branch) = branch {
        details.push(format!("branch={branch}"));
    }
    if let Some(hash) = hash {
        details.push(format!("commit={hash}"));
    }

    details.push(status.to_string());
    details.join(", ")
}

fn main() {
    println!("cargo::rustc-check-cfg=cfg(git_build_info)");

    println!("cargo:rerun-if-env-changed={}", GIT_ENV!());

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());

    // Find the actual Git repository root.
    let root = git(&manifest_dir, &["rev-parse", "--show-toplevel"])
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.clone());

    // Re-run if Git metadata changes. Assume HEAD & index is enough to trigger reliably.
    for path in ["HEAD", "index"] {
        if let Some(path) = git_path(&root, path) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }

    // Track src/ and build.rs
    let src_dir = manifest_dir.join("src");
    let build_rs = manifest_dir.join("build.rs");
    println!("cargo:rerun-if-changed={}", src_dir.display());
    println!("cargo:rerun-if-changed={}", build_rs.display());

    // Obtain commit hash.
    let hash = git(&root, &["rev-parse", "HEAD"]);

    // Obtain branch name (None for detached HEAD).
    let branch = git(&root, &["symbolic-ref", "--quiet", "--short", "HEAD"]);

    // Get the status and check staged, unstaged and untracked changes.
    let maybe_status = git(
        &root,
        &["status", "--porcelain=v1", "--untracked-files=all"],
    )
    .map(|status| !status.is_empty());

    // Assume that git status must succeed. Only enable cfg git_build_info and export GIT_*
    // variables if it ran successfully.
    if let Some(dirty) = maybe_status {
        let status = if dirty { "dirty" } else { "clean" };

        println!("cargo::rustc-cfg=git_build_info");

        println!(
            "cargo:rustc-env=GIT_DETAILS={}",
            version_details(&hash, &branch, status)
        );
        println!("cargo:rustc-env=GIT_HASH={}", hash.unwrap_or_default());
        println!("cargo:rustc-env=GIT_BRANCH={}", branch.unwrap_or_default());
        println!("cargo:rustc-env=GIT_STATUS={}", status);
    }
}
