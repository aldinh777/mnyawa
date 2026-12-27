"""Check the Mnyawa guide and its relative links without network access."""

from pathlib import Path
import re
import sys
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
REQUIRED = [
    "README.md",
    "AGENTS.md",
    "brand/Brand-guide.md",
    "brand/Mnyala-Identity.pdf",
    "brand/svg/full-name-light.svg",
    *(
        f"docs/{name}.md"
        for name in (
            "ARCHITECTURE",
            "CHAINS",
            "DEVELOPMENT",
            "FLOWS",
            "PRODUCT",
            "SECURITY",
            "STORAGE",
            "SYNC",
            "TESTING",
        )
    ),
]


def main():
    errors = []
    for name in REQUIRED:
        path = ROOT / name
        if not path.is_file() or not path.stat().st_size:
            errors.append(f"Required file missing or empty — {name}")

    documents = sorted(ROOT.glob("*.md"))
    for folder in ("docs", "brand"):
        documents.extend(sorted((ROOT / folder).rglob("*.md")))
    count = 0
    for doc in documents:
        for number, line in enumerate(doc.read_text(encoding="utf-8").splitlines(), 1):
            for link in re.findall(r"\[[^\]]*\]\(([^)\s]+)\)", line):
                url = urlsplit(link)
                if url.scheme or url.netloc or not url.path:
                    continue
                count += 1
                path = (doc.parent / unquote(url.path)).resolve()
                if not path.is_relative_to(ROOT) or not path.is_file():
                    errors.append(
                        f"{doc.relative_to(ROOT)}:{number} — invalid local link {link}"
                    )
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"Checked {len(documents)} documents and {count} local links.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
