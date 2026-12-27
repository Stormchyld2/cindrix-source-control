# Owner acceptance findings

Tested build: `ffb2f55b7abeb4c751989cb90e8435ad9ea75b8c`. Owner desktop testing, 2026-12-27. PR #1 remains unmerged. Findings are recorded for consolidated review; recording does not authorize implementation.

## UI-01 — Authentication token type selection

- Status: Open; non-blocking usability improvement.
- Observed: Settings > GitHub Connection accepts classic and fine-grained token formats, but the Create a token on GitHub button opens the classic token creation page with `repo` and `workflow` scopes preselected. There is no token-type selector in the application. The owner can navigate manually to fine-grained tokens in the browser.
- Owner feedback: “the app does not let you select it from a drop down which is ok but not ideal”.
- Proposed improvement: Provide a token-type dropdown with Fine-grained token (recommended) and Classic token options. Open the corresponding GitHub token creation page in the external browser and show appropriate permission guidance for the selected type. Preserve secure token entry and Windows Credential Manager storage.
- Acceptance: Both options open their corresponding GitHub pages, instructions match the selected token type, and no token is exposed or stored insecurely. Existing authentication behavior remains functional.
