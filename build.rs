use std::{
    env,
    fs::OpenOptions,
    io::{Read, Seek, SeekFrom, Write},
    os::fd::AsRawFd,
    path::PathBuf,
};

unsafe extern "C" {
    fn flock(fd: i32, operation: i32) -> i32;
}

fn build_swiftui(root: &std::path::Path) {
    use std::{
        collections::hash_map::DefaultHasher,
        hash::{Hash, Hasher},
        process::Command,
    };
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    fn collect_sources(directory: &std::path::Path, sources: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(directory).expect("read SwiftUI source directory") {
            let entry = entry.expect("read SwiftUI source entry");
            let path = entry.path();
            if entry
                .file_type()
                .expect("read SwiftUI source type")
                .is_dir()
            {
                collect_sources(&path, sources);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "swift")
            {
                sources.push(path);
            }
        }
    }
    let directory = root.join("src/macos/swiftui");
    let mut sources = Vec::new();
    collect_sources(&directory, &mut sources);
    sources.sort();
    assert!(!sources.is_empty(), "SwiftUI sources are missing");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let artifact = out.join("libEngiSwiftUI.dylib");
    let digest_file = out.join("swiftui.digest");
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        other => panic!("Unsupported SwiftUI architecture: {other}"),
    };
    let mut hash = DefaultHasher::new();
    for source in &sources {
        source.strip_prefix(root).unwrap().hash(&mut hash);
        std::fs::read(source)
            .expect("read SwiftUI source")
            .hash(&mut hash);
    }
    arch.hash(&mut hash);
    "swift6-O-macos13-webkit-v2".hash(&mut hash);
    let digest = format!("{}", hash.finish());
    if !artifact.is_file() || std::fs::read_to_string(&digest_file).ok().as_ref() != Some(&digest) {
        let status = Command::new("xcrun")
            .args([
                "swiftc",
                "-swift-version",
                "6",
                "-O",
                "-parse-as-library",
                "-emit-library",
                "-target",
                &format!("{arch}-apple-macosx13.0"),
                "-module-name",
                "EngiSwiftUI",
            ])
            .args([
                "-file-prefix-map",
                &format!("{}=/src/engi-airplane", root.display()),
            ])
            .args(&sources)
            .arg("-o")
            .arg(&artifact)
            .args(["-framework", "AppKit", "-framework", "SwiftUI", "-framework", "WebKit"])
            .status()
            .expect("Run swiftc (install Xcode command-line tools)");
        assert!(status.success(), "SwiftUI frontend compilation failed");
        std::fs::write(&digest_file, digest).unwrap();
    }
    // Watching the directory also catches added, renamed and removed files.
    println!("cargo:rerun-if-changed={}", directory.display());
    for source in &sources {
        println!("cargo:rerun-if-changed={}", source.display());
    }
    println!(
        "cargo:rustc-env=ENGI_AIRPLANE_SWIFTUI_ARTIFACT={}",
        artifact.display()
    );
}

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    build_swiftui(&root);
    // This intentionally absent input makes even a repeated Cargo build receive
    // a new number. Packaging an existing binary preserves its compiled number.
    println!(
        "cargo:rerun-if-changed={}/next-build",
        env::var("OUT_DIR").unwrap()
    );
    println!("cargo:rerun-if-changed=build.rs");
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join(".build-number.lock"))
        .expect("open build-number lock");
    // SAFETY: Hold an exclusive, process-shared lock on this owned descriptor.
    assert_eq!(
        unsafe { flock(lock.as_raw_fd(), 2) },
        0,
        "lock build number"
    );
    let mut counter = OpenOptions::new()
        .read(true)
        .write(true)
        .open(root.join("build-number.txt"))
        .expect("open build-number.txt");
    let mut previous = String::new();
    counter
        .read_to_string(&mut previous)
        .expect("read build number");
    let number = previous
        .trim()
        .parse::<u64>()
        .expect("invalid build number")
        .checked_add(1)
        .expect("build number exhausted");
    let data = format!("{number}\n");
    counter.seek(SeekFrom::Start(0)).unwrap();
    counter
        .write_all(data.as_bytes())
        .expect("write build number");
    counter.set_len(data.len() as u64).unwrap();
    counter.sync_data().unwrap();
    println!("cargo:rustc-env=ENGI_AIRPLANE_BUILD={number}");
    println!(
        "cargo:rustc-env=ENGI_AIRPLANE_VERSION={}+{number}",
        env::var("CARGO_PKG_VERSION").unwrap()
    );
}
