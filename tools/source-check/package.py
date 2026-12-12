"""将已编译的新版图源打包到 public，并同步两份索引；不会替代实站验证。"""

import json
import re
import shutil
import sys
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

try:
    import tomllib
except ModuleNotFoundError:
    tomllib = None


def read_crate_name(cargo_toml: Path) -> str:
    text = cargo_toml.read_text(encoding="utf-8")
    if tomllib is not None:
        return tomllib.loads(text)["package"]["name"].replace("-", "_")
    match = re.search(r'(?m)^name\s*=\s*"([^"]+)"', text)
    if not match:
        raise ValueError(f"Unable to parse package name from {cargo_toml}")
    return match.group(1).replace("-", "_")


def resolve_wasm(source: Path, crate: str) -> Path:
    candidates = [
        Path(f"target/wasm32-unknown-unknown/release/{crate}.wasm"),
        source / f"target/wasm32-unknown-unknown/release/{crate}.wasm",
    ]
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    raise FileNotFoundError(f"Compiled WASM not found for {crate} in {candidates}")


def resolve_icon(res_dir: Path) -> Path:
    for name in ("icon.png", "Icon.png"):
        path = res_dir / name
        if path.is_file():
            return path
    raise FileNotFoundError(f"Missing icon.png in {res_dir}")


def package_source(name: str, allow_same_version: bool = False) -> None:
    if not name.startswith("zh.") or "/" in name or "\\" in name:
        raise ValueError("Invalid source directory")
    source = Path("src/rust") / name
    metadata = json.loads((source / "res/source.json").read_text())
    if metadata.get("deprecated"):
        raise ValueError("Deprecated source must be explicitly restored before publishing")
    info = metadata["info"]
    crate = read_crate_name(source / "Cargo.toml")
    wasm = resolve_wasm(source, crate)
    if not wasm.read_bytes().startswith(b"\x00asm\x01\x00\x00\x00"):
        raise ValueError("Invalid compiled WASM")
    public = Path("public")
    index = json.loads((public / "index.min.json").read_text())
    if not isinstance(index, dict) or not isinstance(index.get("sources"), list):
        raise ValueError("Expected new Aidoku source list object format in public/index.min.json")
    sources = index["sources"]
    entries = [entry for entry in sources if entry["id"] == info["id"]]
    if entries:
        if allow_same_version:
            if entries[0]["version"] > info["version"]:
                raise ValueError("source.json version cannot decrease below published version")
        elif entries[0]["version"] >= info["version"]:
            raise ValueError("Increment source.json version before replacing a published package")
    filename = f"{info['id']}-v{info['version']}"
    output = public / "sources" / f"{filename}.aix"
    icon_src = resolve_icon(source / "res")
    with ZipFile(output, "w", ZIP_DEFLATED) as package:
        for resource in sorted((source / "res").iterdir()):
            if resource.is_file():
                arcname = "Payload/icon.png" if resource.name.lower() == "icon.png" else f"Payload/{resource.name}"
                package.write(resource, arcname)
        package.write(wasm, "Payload/main.wasm")
    with ZipFile(output) as package:
        if package.testzip() is not None:
            raise ValueError("Invalid package archive")
    shutil.copyfile(icon_src, public / "icons" / f"{filename}.png")
    languages = info.get("languages") or (
        [item["code"] for item in metadata.get("languages", [])]
        if metadata.get("languages")
        else [info["lang"]]
    )
    base_url = info.get("url") or (info["urls"][0] if info.get("urls") else None)
    content_rating = info.get("contentRating", info.get("nsfw", 0))
    entry = {
        "id": info["id"],
        "name": info["name"],
        "version": info["version"],
        "iconURL": f"icons/{filename}.png",
        "downloadURL": f"sources/{filename}.aix",
        "languages": languages,
        "contentRating": content_rating,
    }
    if info.get("altNames"):
        entry["altNames"] = info["altNames"]
    if base_url:
        entry["baseURL"] = base_url
    if info.get("minAppVersion"):
        entry["minAppVersion"] = info["minAppVersion"]
    if info.get("maxAppVersion"):
        entry["maxAppVersion"] = info["maxAppVersion"]
    if entries:
        sources[sources.index(entries[0])] = entry
    else:
        sources.append(entry)
        sources.sort(key=lambda item: item["id"])
    (public / "index.json").write_text(json.dumps(index, ensure_ascii=False, indent=2) + "\n")
    (public / "index.min.json").write_text(json.dumps(index, ensure_ascii=False, separators=(",", ":")))
    print(f"Packaged {info['id']} v{info['version']}: {output}")


def main():
    args = sys.argv[1:]
    allow_same = False
    if "--allow-same-version" in args:
        allow_same = True
        args.remove("--allow-same-version")
    if not args:
        raise SystemExit("Usage: python3 tools/source-check/package.py [--allow-same-version] zh.source [...]")
    for name in args:
        package_source(name, allow_same_version=allow_same)


if __name__ == "__main__":
    main()
