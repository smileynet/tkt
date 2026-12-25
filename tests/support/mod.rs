//! Setup shared by the test files. Starting programs is most of the suite's time, on Windows
//! above all, so work that is the same for many tests happens once per run.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// A directory of repositories, built once with real Git and then written out for each test.
pub struct Template {
    origin: PathBuf,
    dirs: Vec<PathBuf>,
    files: Vec<(PathBuf, Vec<u8>)>,
}

impl Template {
    pub fn capture(build: impl FnOnce(&Path)) -> Self {
        fn walk(root: &Path, dir: &Path, template: &mut Template) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                let relative = path.strip_prefix(root).unwrap().to_owned();
                if path.is_dir() {
                    template.dirs.push(relative);
                    walk(root, &path, template);
                } else if path.extension().is_none_or(|kind| kind != "sample") {
                    template
                        .files
                        .push((relative, std::fs::read(&path).unwrap()));
                }
            }
        }
        let temp = tempfile::tempdir().unwrap();
        build(temp.path());
        let mut template = Self {
            origin: temp.path().to_owned(),
            dirs: Vec::new(),
            files: Vec::new(),
        };
        walk(temp.path(), temp.path(), &mut template);
        template
    }

    /// Write the repositories under `root`, with remotes pointing at their copies there.
    pub fn write(&self, root: &Path) {
        for dir in &self.dirs {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for (relative, bytes) in &self.files {
            let path = root.join(relative);
            if relative.file_name().is_some_and(|name| name == "config") {
                let mut text = String::from_utf8(bytes.clone()).unwrap();
                for spelling in [
                    |path: &Path| path.to_str().unwrap().replace('\\', "\\\\"),
                    |path: &Path| path.to_str().unwrap().replace('\\', "/"),
                ] {
                    text = text.replace(&spelling(&self.origin), &spelling(root));
                }
                std::fs::write(path, text).unwrap();
            } else {
                std::fs::write(path, bytes).unwrap();
            }
        }
        // The index remembers the original files' timestamps.
        for dir in self.dirs.iter().filter(|dir| dir.ends_with(".git")) {
            assert!(Command::new("git")
                .arg("-C")
                .arg(root.join(dir.parent().unwrap()))
                .args(["update-index", "-q", "--refresh"])
                .status()
                .unwrap()
                .success());
        }
    }
}

/// Directory holding the stand-in `git` that injects races; put it first on PATH.
pub fn git_cas_probe() -> &'static Path {
    static PROBE: OnceLock<PathBuf> = OnceLock::new();
    PROBE.get_or_init(|| {
        let source = include_str!("git_cas_probe.rs");
        let mut hash = DefaultHasher::new();
        source.hash(&mut hash);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("git-cas-probe-{:x}", hash.finish()));
        let name = if cfg!(windows) { "git.exe" } else { "git" };
        if !dir.join(name).is_file() {
            std::fs::create_dir_all(&dir).unwrap();
            let building = dir.join(format!("building-{}", std::process::id()));
            let output = Command::new("rustc")
                .args(["--edition=2021", "-o"])
                .arg(&building)
                .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/git_cas_probe.rs"))
                .env("DO_NOT_TRACK", "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "Git probe compilation: {output:?}");
            std::fs::rename(&building, dir.join(name)).unwrap();
        }
        dir
    })
}
