# Approved visual design

The owner approved the supplied mockups (Repositories, Dashboard, Changes, History, Branches/Conflicts, Actions, Releases, Settings) as the **visual baseline**. They are a visual reference only: every repository name, branch, status, count and indicator shown by the application comes from real application state (Git, settings store, GitHub API), never from mockup content.

## System
- Dark Cindrix theme, frameless window with a custom title bar (Logo, "Git & GitHub Management", Git version indicator, GitHub connection indicator).
- Left navigation: Repositories, Changes (with live count badge), History, Branches, Actions, Releases; Settings and the Workspace switcher pinned at the bottom. Active item uses the filled blue state.
- Repository header on every repository screen: name, `owner / repo`, branch switcher, Fetch, Pull, Push (blue primary). Push is always an explicit user action.
- Screens use bordered panels on the app background, a segmented tab strip under the header, compact summary cards (Branches, Releases) and a split list/detail layout (History, Branches, Changes).
- Tokens live in `src/lib/styles/tokens.css`, shared rules in `base.css`. Key values: app/workspace `#080E16` (owner-specified 2026-12-31; was `#08131f`), sidebar `#06101c`, panel `#0c1927`, primary `#0191f9`, active nav `#005594`, ok `#22b949`, warn `#f9bf1a`, diff add `#14462a`, diff delete `#4a212a`. Typography is the system UI stack at 14px base; monospace for paths, hashes and diffs.

## Deliberate differences from the mockups (honest list)
- The logo is a placeholder "C" mark; the official artwork was not available at usable resolution.
- The Actions test-result count panel is omitted: GitHub REST exposes no reliable source for it.
- "File icons and syntax highlighting" in Settings is omitted (not implemented).
- No update-check control: the application never contacts the internet on its own.
- Rows in Repositories and Branches are close to, but not pixel-identical with, the mockups.
