import argparse
import gzip
import hashlib
import tarfile
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def build_zip(archive, paths):
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as output:
        for source, destination, executable in paths:
            entry = zipfile.ZipInfo(destination)
            entry.external_attr = (0o755 if executable else 0o644) << 16
            output.writestr(entry, source.read_bytes(), compress_type=zipfile.ZIP_DEFLATED)


def build_tar(archive, paths):
    with archive.open("wb") as stream, gzip.GzipFile(filename="", mode="wb", fileobj=stream, mtime=0) as compressed, tarfile.open(fileobj=compressed, mode="w") as output:
        for source, destination, executable in paths:
            entry = tarfile.TarInfo(destination)
            entry.size = source.stat().st_size
            entry.mode = 0o755 if executable else 0o644
            with source.open("rb") as file:
                output.addfile(entry, file)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("platform", choices=("linux-x64", "windows-x64"))
    parser.add_argument("--binary-dir", type=Path, default=ROOT / "target/release")
    parser.add_argument("--output-dir", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    version = next(line.split('"')[1] for line in (ROOT / "Cargo.toml").read_text().splitlines() if line.startswith("version ="))
    prefix = f"electra-{version}-{args.platform}"
    windows = args.platform == "windows-x64"
    suffix = ".exe" if windows else ""
    paths = [(args.binary_dir / (name + suffix), f"{prefix}/{name}{suffix}", True) for name in ("electra", "electra-gui")]
    fixed = [ROOT / name for name in ("LICENSE", "THIRD_PARTY_NOTICES.md", "README.md", "Cargo.lock")]
    included = fixed + sorted(path for directory in ("examples", "licenses", "docs") for path in (ROOT / directory).iterdir() if path.is_file())
    paths.extend((path, f"{prefix}/{path.relative_to(ROOT).as_posix()}", False) for path in included)
    args.output_dir.mkdir(parents=True, exist_ok=True)
    name = f"{prefix}.zip" if windows else f"{prefix}.tar.gz"
    destination = args.output_dir / name
    with tempfile.TemporaryDirectory(dir=args.output_dir, prefix="packaging-") as work:
        temporary = Path(work) / name
        if windows:
            build_zip(temporary, paths)
        else:
            build_tar(temporary, paths)
        if temporary.stat().st_size > 30_000_000:
            raise RuntimeError(f"Portable archive exceeds 30 MB: {temporary.stat().st_size} bytes")
        digest = hashlib.sha256(temporary.read_bytes()).hexdigest()
        temporary.replace(destination)
        checksum = Path(work) / "checksum"
        checksum.write_text(f"{digest}  {name}\n", encoding="ascii", newline="\n")
        checksum.replace(destination.with_name(f"{name}.sha256"))
    print(f"{destination}: {destination.stat().st_size:,} bytes")


if __name__ == "__main__":
    main()
