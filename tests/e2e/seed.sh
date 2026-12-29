#!/usr/bin/env bash
# Seeds controlled test repositories for UI end-to-end runs. Usage: seed.sh <root>
# Creates real repos with real bare remotes (no network): Blackbox (3 uncommitted changes), Foundation (clean),
# Avendria (3 commits ahead), Codex (1 behind), Imprint (clean).
set -euo pipefail
R="$1"; rm -rf "$R"; mkdir -p "$R/remotes" "$R/work"
export GIT_AUTHOR_NAME=Stormchyld2 GIT_AUTHOR_EMAIL=jay@example.invalid GIT_COMMITTER_NAME=Stormchyld2 GIT_COMMITTER_EMAIL=jay@example.invalid
mk() { # name
  git init -q --bare --initial-branch=main "$R/remotes/$1.git"
  git clone -q "$R/remotes/$1.git" "$R/work/$1" 2>/dev/null
  git -C "$R/work/$1" config user.name Stormchyld2; git -C "$R/work/$1" config user.email jay@example.invalid; git -C "$R/work/$1" config commit.gpgsign false
  git -C "$R/work/$1" remote set-url origin "https://github.com/Stormchyld2/$1.git"  # cosmetic slug; pushurl keeps local bare
  
  git -C "$R/work/$1" config url."$R/remotes/$1.git".insteadOf "https://github.com/Stormchyld2/$1.git"
}
c() { git -C "$R/work/$1" add -A; GIT_COMMITTER_DATE="$3" git -C "$R/work/$1" commit -q --date "$3" -m "$2"; }
for n in Blackbox-Protocol-Tabletop Cindrix-ttrpg-foundation Avendria-Legacy cindrix-codex cindrix-imprint; do mk $n; done
B="$R/work/Blackbox-Protocol-Tabletop"
mkdir -p "$B/docs" "$B/src/lib"
printf '# Blackbox Protocol\n\nCindrix Source Control is a standalone Windows\ndesktop application for managing Git and GitHub\nrepositories.\n\nThe repository will be private during development.\n\nIt provides a complete graphical workflow for\nlocal and remote source control operations without\nrequiring a terminal.\n' > "$B/README.md"
printf '# Guardrails\n\n- Jay is sole owner.\n' > "$B/AGENTS.md"
c Blackbox-Protocol-Tabletop "Project initialization and base configuration" "2026-12-22T11:09:00"
printf 'export const a = 1;\n' > "$B/src/lib/a.ts"; c Blackbox-Protocol-Tabletop "Initial UI framework and navigation" "2026-12-23T18:51:00"
printf 'export const b = 2;\n' > "$B/src/lib/b.ts"; c Blackbox-Protocol-Tabletop "Repository management and template creation" "2026-12-24T14:26:00"
git -C "$B" push -q -u origin main 2>/dev/null
git -C "$B" tag -a v0.1.0 -m "First development tag"
git -C "$B" branch development; git -C "$B" branch feature/source-control
printf '# Blackbox Protocol\n\nCindrix Source Control is a standalone Windows\ndesktop application for managing Git and GitHub\nrepositories.\n\nThe repository will remain public during development\nand will be changed to private after final acceptance.\n\nIt provides a complete graphical workflow for\nlocal and remote source control operations without\nrequiring a terminal.\n' > "$B/README.md"
printf '# Guardrails\n\n- Jay is sole owner.\n- Public during development.\n' > "$B/AGENTS.md"
printf '# Roadmap\n\n1. Ship it.\n' > "$B/docs/SOURCE-CONTROL-ROADMAP.md"
F="$R/work/Cindrix-ttrpg-foundation"; printf 'foundation\n' > "$F/README.md"; c Cindrix-ttrpg-foundation "Foundation v2.1 promotion" "2026-12-24T14:37:00"; git -C "$F" push -q -u origin main 2>/dev/null
A="$R/work/Avendria-Legacy"; printf 'a\n' > "$A/a.txt"; c Avendria-Legacy "base" "2026-12-20T10:00:00"; git -C "$A" push -q -u origin main 2>/dev/null; git -C "$A" switch -q -c design; git -C "$A" push -q -u origin design 2>/dev/null
for i in 1 2 3; do echo $i >> "$A/a.txt"; c Avendria-Legacy "design work $i" "2026-12-25T18:0$i:00"; done
X="$R/work/cindrix-codex"; printf 'codex\n' > "$X/c.txt"; c cindrix-codex "codex base" "2026-12-23T10:00:00"; git -C "$X" push -q -u origin main 2>/dev/null; git -C "$X" switch -q -c dev; git -C "$X" push -q -u origin dev 2>/dev/null
git clone -q "$R/remotes/cindrix-codex.git" "$R/other" 2>/dev/null; git -C "$R/other" config user.name O; git -C "$R/other" config user.email o@example.invalid; git -C "$R/other" switch -q dev; echo x >> "$R/other/c.txt"; git -C "$R/other" commit -qam "remote change" --date 2026-12-24T18:48:00; git -C "$R/other" push -q origin dev 2>/dev/null; git -C "$X" fetch -q origin
I="$R/work/cindrix-imprint"; printf 'imprint\n' > "$I/i.txt"; c cindrix-imprint "imprint base" "2026-12-24T11:30:00"; git -C "$I" push -q -u origin main 2>/dev/null
echo seeded
