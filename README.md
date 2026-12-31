# Cindrix Source Control — Beginner's User Guide

You do not need to know Git commands or programming to use this guide. Follow the numbered steps for the job you want to accomplish. This guide describes what the current portable Windows application actually does. Features that are not built yet are listed in section 20 rather than described as if they existed.

## Contents
- [1. Understand the basics](#1-understand-the-basics)
- [2. First launch and settings](#2-first-launch-and-settings)
- [3. Connect GitHub](#3-connect-github)
- [4. Open a repository](#4-open-a-repository)
- [5. Understand the screen](#5-understand-the-screen)
- [6. Save changes into Git history](#6-save-changes-into-git-history)
- [7. Undo uncommitted changes](#7-undo-uncommitted-changes)
- [8. Fetch, pull, push and sync](#8-fetch-pull-push-and-sync)
- [9. View history and recover files](#9-view-history-and-recover-files)
- [10. Create and switch branches](#10-create-and-switch-branches)
- [11. Merge branches](#11-merge-branches)
- [12. Resolve merge conflicts](#12-resolve-merge-conflicts)
- [13. Edit files in the app](#13-edit-files-in-the-app)
- [14. Release and repository management](#14-release-and-repository-management)
- [15. Terminal, Output and Problems](#15-terminal-output-and-problems)
- [16. Check the project's environment](#16-check-the-projects-environment)
- [17. Run checks, tests and builds](#17-run-checks-tests-and-builds)
- [17a. Settings > Editor](#17a-settings--editor)
- [18. Everyday workflow](#18-everyday-workflow)
- [19. Troubleshooting](#19-troubleshooting)
- [20. Other features and project documentation](#20-other-features-and-project-documentation)

## 1. Understand the basics

Git records versions of files. GitHub is an optional online service where you can store and share Git repositories. Cindrix Source Control is the graphical application that lets you use both.

A **repository** is a project folder with Git history. Your **local repository** lives on your computer. A **remote repository** is a separate copy, usually on GitHub. Saving a document on your computer does not automatically save it to GitHub.

Think of the workflow as four separate steps:

1. Edit and save a file on your computer.
2. Stage the changes you want to record.
3. Commit the staged changes into your local history.
4. Push the commits to GitHub if you want them published there.

| Term | Plain English |
|---|---|
| Working tree / working copy | The actual files you can open and edit on your computer. |
| Stage / index | The selection of file changes prepared for your next commit. |
| Commit | A recorded snapshot of staged changes, with a message describing the work. |
| SHA | A unique identifier for a commit; the app often shows its first seven characters. |
| Branch | A separate line of project history, allowing work without changing another branch. |
| main | A common name for the primary branch; not every repository uses this name. |
| HEAD | The currently checked-out commit. |
| Clone | Download a repository and its history into a new local folder. |
| Checkout / switch | Change which branch your local files represent. |
| Upstream | The remote branch associated with your local branch. |
| Fetch | Download remote history information without integrating it into your current files. |
| Pull | Bring remote changes into your current local branch. |
| Push | Send local commits to a remote branch. |
| Merge | Combine the history of two branches. |
| Conflict | Git needs you to decide how to combine incompatible changes. |
| Clean | No outstanding staged or unstaged changes reported in the working tree. |

**Important:** Clean does not mean pushed. You can have a clean working tree and several local commits waiting to be published. A private GitHub repository is not a substitute for an independent backup.

## 2. First launch and settings

1. Extract the entire portable ZIP to a writable folder on your Windows computer. Do not run the executable from inside the ZIP.
2. Keep the supplied files together, including CindrixSourceControl.exe, cindrix-portable.flag and PROVENANCE.txt if supplied.
3. Double-click CindrixSourceControl.exe.
4. The portable application creates a CindrixData folder for its settings. Do not delete it when updating the program; it contains local preferences and repository mappings.
5. Check the top bar for a green Git indicator and version. Git must be installed on Windows; the app uses your installed Git rather than implementing its own.
6. Click **Settings** in the lower-left corner and open **General**.
7. Review the default workspace location, Git identity, default branch, pull strategy and Auto-refresh repository status setting. The workspace location is a default, not a requirement to move existing repositories.
8. If Git identity is missing, configure your name and email using the available settings or Git configuration. These identify your commits; they are not your GitHub password. Existing repository Git configuration may take precedence over application fallback settings.
9. Keep the default Merge pull strategy unless you understand the alternative offered by your build. Enable auto-refresh if you want the app to notice file changes periodically.

If Git is missing, install Git for Windows from https://git-scm.com/download/win and restart the application. If the data folder cannot be created, move the portable application to a writable folder or correct the folder permissions. Do not delete existing data as a first troubleshooting step.

You can use local repositories without connecting GitHub. An internet connection is required for online operations, not local commits.

## 3. Connect GitHub

### Create a token

A token is a secret credential that allows the app to act on your GitHub account within the permissions you grant. Never paste it into a document, chat, repository or commit message.

1. Open **Settings > GitHub Connection**.
2. Click **Create a token on GitHub**. This opens your browser. The current build opens the classic token creation page; it does not offer a token-type dropdown.
3. To use a fine-grained token instead, open https://github.com/settings/personal-access-tokens/new in your browser.
4. Sign into GitHub, give the token a descriptive name, select an expiration and choose the correct resource owner.
5. Select the repositories you want the application to manage. For least privilege, select only those needed.
6. Under repository permissions, grant the access needed for your intended operations:

| Permission | When needed |
|---|---|
| Metadata: Read | Basic repository information; GitHub normally grants this automatically. |
| Contents: Read | Read repository contents and clone/pull private repositories. |
| Contents: Read and write | Push commits and perform supported content/tag/release operations. |
| Actions: Read | View workflow runs, logs and artifacts. |
| Actions: Read and write | Dispatch, cancel or rerun workflows where supported. |
| Administration | Only for repository administration that actually requires it; read access is not sufficient for administrative writes. |

Additional permissions can be required for specific operations, such as modifying workflow files. Organization policies may require approval or restrict access. Do not grant broad permissions merely to eliminate an error. Classic tokens use different scopes; the current shortcut preselects repo and workflow, which can be broader than necessary.

7. Generate the token and copy it from GitHub. GitHub may display the secret only once.
8. Return to the application's GitHub Connection page, paste the token into its credential field and use the connection control.
9. Verify that the header reports **GitHub: Connected** with your account name.
10. Review the separate GitHub API and repository-list status. Click **Refresh** if needed.
11. For Git transport, choose **My GitHub token (via secure helper)** if you want Git to use the application token, or use your configured Git credential helper/SSH if appropriate.
12. After mapping a repository, use **Test Git** to verify that Git can reach its remote. A successful API connection alone does not prove Git transport works or that you have write permission.

The app uses Windows Credential Manager for the secret. Do not store the token in CindrixData manually. Disconnect removes the app's stored credential but does not delete your local repositories. Revoke a compromised token in GitHub immediately. If a replacement portable build loses local account metadata, Refresh can recover a valid stored credential; repository mappings may still need to be restored.

## 4. Open a repository

### Clone a GitHub repository for the first time

1. Click **Repositories** in the left sidebar.
2. Refresh the GitHub repository list if necessary.
3. Select the correct owner/repository from the available repository selector. Check the name and Public/Private badge.
4. Open the **Clone** operation.
5. Choose the parent folder on your computer using the folder browser. The app shows the proposed destination including the repository name.
6. Check the destination. Use an empty suitable folder; do not clone over existing project files.
7. Click **Clone** and wait for completion.
8. Look for the successful clone notification and confirm the repository appears in the workspace with the correct local path and branch.

Clone downloads files and history; it does not publish anything. You can now open the local project folder in Windows File Explorer and edit files using your preferred editor.

### Open an existing local repository

Use **Repositories > Open Local** (or the existing-local-folder mapping control for the selected remote). Browse to the actual repository folder, not its parent and not the .git subfolder. Confirm the mapping, verify the remote identity and check the active branch. Do not clone again merely because a mapping was lost. If the existing remote differs from the selected GitHub repository, stop and investigate rather than replacing it blindly.

### How the app knows which GitHub repository a folder belongs to

A workspace belongs to the GitHub repository named by its **origin** remote, never by the name of its folder. You can clone `my-repo` into a folder called `my-repo-test`, or clone the same repository twice into two folders: the app shows both as workspaces of the same GitHub repository. **Repositories** shows "On this computer ×2" in that case, and the clone window marks repositories you already have. **Open on GitHub** always opens the repository of the row you used. If you change a remote outside the app, the stored link is corrected the next time the list refreshes. The app never deletes or re-clones your folders to do this.

### Switch repositories

Select the intended repository in Repositories or the available workspace selector. Verify the repository name, local folder and branch before editing or performing Git operations. Unsaved work in external editors must be saved or handled separately; Git cannot see unsaved editor buffers.

## 5. Understand the screen

### The navigation strip on the left

The window opens maximized. The strip on the left starts **collapsed**: a narrow column of icons. Hover an icon to see its name. Click the **Expand navigation** icon at the bottom to show the labels and the Workspace card, and **Collapse navigation** to shrink it again. Your choice is remembered. Expanding or collapsing never closes a page and never loses what you were typing.

| Icon / label | What it is for |
|---|---|
| Repositories | Discover, clone, open, create and map repositories. |
| Files | Browse and edit the repository's files (section 13). |
| Changes | Review working files, stage/unstage, discard and commit. |
| History | Inspect commits, file changes and older versions; restore or revert. |
| Branches | Create, rename, switch and merge branches; resolve conflicts. |
| Environment | See which tools and dependencies the project needs (section 16). |
| Code Testing | Run the project's own checks, tests and builds (section 17). |
| Actions | GitHub-hosted workflow runs and related operations. |
| Releases | Tags and GitHub release management. |
| Settings | Git, GitHub connection, optional modules and application preferences. |
| Switch Workspace (layers icon, or the Workspace card when expanded) | Opens a window listing your repositories; pick one and the whole app moves to it. |
| Bell (top right) | Notification history, including messages that have already disappeared. |

A small dot on Changes means the repository has uncommitted changes. Files, Environment and Code Testing are optional modules: turn any of them off under **Settings > Preferences > Optional modules** and its icon disappears. Your saved tasks, open files and layouts are kept and return when you turn it back on.

Other controls:

| Control | What it is for |
|---|---|
| Top-right branch dropdown | Shows the current branch; verify it before changing files. |
| Fetch / Pull / Push | Remote operations; see section 8. |
| Workspace indicator | Shows selected repository and working-tree status. |
| Terminal / Output / Problems (bottom bar) | Show or hide the bottom panels (section 15). |

The branch screen also shows local and remote branch counts, merge status and ahead/behind counts. Ahead means local commits not present on the tracked remote branch; behind means remote commits not integrated locally. Counts are based on the last fetch, not necessarily the current GitHub state. A branch with no upstream has no meaningful tracked comparison even if the display shows zero. An empty repository list does not prove all repositories are synchronized.

## 6. Save changes into Git history

### Edit, review and stage

1. Verify the repository and current branch in the header.
2. Open the local file in your editor, make the intended changes and save it.
3. Return to Cindrix and click **Changes**.
4. Select the changed file. Review the diff (the comparison between versions). Added and removed lines show what changed; they are not necessarily entire added/deleted files.
5. Use the file's stage control to move the intended changes into the staged section. Review which files are staged before committing. Stage only the work that belongs together.
6. If you staged something accidentally, use its unstage control. Unstaging removes it from the next commit but normally leaves your edits on disk.
7. If a file appears in both staged and unstaged sections, it has additional changes after staging. Review each comparison separately. Staging is not a permanent selection of all future edits.

### Commit locally

1. In **Changes**, verify the staged list.
2. Enter a meaningful message in the commit message field, for example: Update chapter three dialogue.
3. Click **Commit Locally**. This button requires staged changes and a nonempty message.
4. Wait for the result. Check **History** for the new commit and return to Changes to see any remaining edits.
5. If the file list or ahead count briefly looks stale, allow refresh or refresh manually before repeating the operation.

### Commit and push in one step

Next to **Commit Locally** there is a **Commit & Push** button (it is also in the small arrow menu). It first creates the local commit. Only if that succeeds does it push the current branch to its remote. If the commit fails (for example a Git hook rejects it) nothing is pushed. If the commit succeeds but the push fails (no network, no permission, a protected branch), your commit stays safe on your computer, a message explains what went wrong, and you can fix the problem and press **Push** or **Commit & Push** again. Nothing is ever published unless you press one of these buttons.

### Commit a file from the editor

In **Files**, the **Commit…** button saves the open file and takes you to **Changes** with that file selected. It does not stage anything for you; stage what belongs together there, write the message and commit as usual.

A local commit does not publish to GitHub. Unstaged changes are not included. A clean workspace after committing means no pending file changes, not necessarily that your commit is online. If a commit fails due to identity or a Git hook, read the error and correct the cause; do not bypass checks blindly.

## 7. Undo uncommitted changes

**Discard is not the same as Unstage.** Unstage keeps edits. Discard can permanently remove edits that have never been committed.

### Discard changes to a tracked file

1. Open **Changes** and select the file in the unstaged section.
2. Review its diff to make sure you really want to lose those changes.
3. Use **Discard** and read the confirmation before accepting.
4. Check the resulting diff and file contents.

If the file also has staged changes, discarding unstaged changes restores the staged version, not necessarily the last commit. To discard all uncommitted changes to a tracked file, first unstage the staged changes, then review and discard the remaining unstaged changes. Back up anything you might need first.

### Discard an untracked file

An untracked file has not been added to Git history. Select it in Changes, choose Discard and read the confirmation: this may delete the actual file from disk. Do not assume Git can recover it. Cancel if unsure.

## 8. Fetch, pull, push and sync

### Fetch — check what is online

1. Select the correct repository and branch.
2. Click **Fetch** in the header.
3. Wait for completion and review ahead/behind counts.

Fetch updates remote tracking information. It does not integrate incoming changes into your checked-out files. If you are behind, use Pull when ready.

### Pull — bring incoming changes into your local branch

1. Verify the branch and its upstream.
2. Save external editor buffers and review Changes. Prefer a clean working tree; commit or otherwise safely preserve work before pulling.
3. Click **Pull** and review any prompt.
4. Wait for completion. Check the incoming count, History and actual files.
5. If Git stops with conflicts, follow section 12. Do not keep pressing Pull.

Pull can change files on your computer. Reload externally edited files if your editor has an older version open. Pull does not publish your local commits.

### Push — publish local commits

1. Verify repository, remote, branch and outgoing commits in History.
2. Click **Push**.
3. If the branch has no upstream, review the proposed remote branch and confirm publication only if intended.
4. Wait for success and verify the outgoing count and remote branch.

Push publishes commits, not just the selected file or latest commit. All outgoing commits included by the push may be published. Uncommitted edits remain local. If Push fails, your local commit normally remains available; do not discard or recreate it. Fetch and inspect if the remote has advanced. Never force push as a routine fix.

### Sync

Where **Sync** is available, it combines incoming integration and outgoing publication. Review both directions before using it; it is not just a refresh. If you only want to check remote status, use Fetch. If you only want incoming changes, use Pull. If a merge or pull fails, stop and resolve the problem before publication.

## 9. View history and recover files

### Inspect a commit

1. Click **History**.
2. Choose the desired branch in the history selector; this filters history and is not the same as switching the working branch.
3. Use the time, commit type or search filters if needed.
4. Select a commit in the left list.
5. Read its SHA, author, date, message and changed-file list.
6. Select a changed file and use **Diff** to compare changes, **File** to read the historical version, or **History** to see that file's recorded changes.
7. **View Diff** opens the commit comparison. A merge may show no changed files in the displayed comparison even though it combines history.

Viewing history does not alter your current files.

### Restore one file from an older commit

1. Verify the active working branch and preserve any uncommitted edits to the target file.
2. In History select the commit containing the desired version.
3. Select the file, open its historical File view and choose **Restore this version**.
4. Read the confirmation carefully; check the file and version.
5. Confirm and open **Changes**. Review the restored file against the current version.
6. Stage and commit the restoration if you want it recorded; push separately if desired.

Restore changes the working copy of that file. It does not move the entire branch backward or erase intervening commits. If the restored content differs from the current commit it should appear as an uncommitted change.

### Revert a commit

Use this when you want to undo the effect of an already recorded commit while keeping history.

1. Make sure your working tree is clean.
2. Open **History** and select the commit you intend to undo.
3. Click **Revert Commit**.
4. Read the confirmation: a new local commit will reverse the selected changes; existing history is not rewritten.
5. Confirm. If a conflict occurs, resolve or abort the operation using the controls provided for that operation.
6. Verify the new Revert commit in History and inspect its diff. Push only if you want the reversal published.

Reverting an ordinary commit is different from restoring a single file. Reverting merge commits may require additional parent selection; do not assume that ordinary revert instructions apply.

## 10. Create and switch branches

A branch lets you work on an alternative version without changing the primary branch. For example, create chapter-revision from main to revise a chapter while keeping main intact.

### Create a branch

1. Save external editor buffers and ensure your working tree is clean.
2. Click **Branches > Local Branches**.
3. Check the **Current Branch** in the header. This is the starting point if you create from the current branch.
4. Click **Create Branch**.
5. Enter a descriptive name, such as chapter-revision. Avoid spaces; use hyphens.
6. Verify the starting branch/commit and checkout option if displayed. Confirm creation.
7. Verify the new branch appears in Local Branches. If it is not active, switch to it using the next procedure.

A new branch initially shares the starting commit. It is local until explicitly published. No upstream is normal for a newly created local branch.

### Switch to another branch

**Selecting a branch in the list does not switch to it.**

1. Open **Branches > Local Branches**.
2. Click the desired branch in the left list. Its details appear on the right.
3. Click **Switch To** in the right panel.
4. Wait for completion.
5. Verify the top-right branch dropdown and Current Branch both show the intended branch. The active branch also has an Active label/checkmark.
6. Reload files in external editors before editing. Switching may replace working files with the selected branch's versions.

If Switch To is disabled because the selected branch is already active, no switch is necessary. If uncommitted changes block switching, preserve them first. Do not discard work simply to change branches.

### Rename a branch

*What it does:* changes a branch's name on your computer and, only if you choose, on GitHub. *When:* the name is wrong or the plan changed. *Where:* **Branches > Rename Branch…**, or right-click a branch in the list. *Changes:* the local branch name, its upstream setting and (optional) the branch on GitHub; commits are never touched.

1. Select the branch and press **Rename Branch…**. Type the new name. If it is unchanged, the dialog says there is nothing to do.
2. The dialog lists two separate lines, **On this computer** and **On GitHub**, each saying exactly what will happen. Renaming the default branch on GitHub shows an extra warning; the GitHub step needs you to type the branch name.
3. Confirm. The two parts succeed or fail independently. If the local rename worked and GitHub refused (permissions, protection rules, offline), the dialog keeps the finished part, explains the reason and offers **Retry on GitHub**. Nothing is rolled back behind your back.

**Fetch and renamed branches.** After a branch is renamed on GitHub, **Fetch** removes the old remote-tracking name and then asks GitHub for its real branch list. The message says what was removed and warns if anything is still out of step; it never reports plain success while a stale name remains. Your local branches and commits are kept.

### Local versus remote branches

Local Branches shows branches on your computer. Remote Branches shows known remote tracking branches; Fetch refreshes this information. To work on a remote-only branch, use the available checkout/local tracking operation and verify the resulting local branch and upstream. Do not confuse selecting a remote branch with checking it out.

The branch context menu (three dots) includes **Set upstream** where applicable. Use it only to associate the intended local branch with the correct remote branch. Push can publish a new local branch. Do not delete branches just because they have no upstream.

## 11. Merge branches

Merging brings work from one branch into another. The **active branch receives the changes**. The branch selected for merging supplies the incoming changes.

Example: You finished chapter-revision and want to bring it into main. Switch to main first, then select chapter-revision without switching to it.

1. Save files and commit the work on the source branch.
2. Switch to the destination branch using section 10.
3. Confirm the destination is shown in the top-right dropdown and Current Branch.
4. In **Branches > Local Branches**, select the source branch in the left list. Do not click Switch To.
5. Click **Merge into [destination branch]…** in the right panel. Read the destination name in the button.
6. Review the confirmation and proceed only if source and destination are correct.
7. If Git completes the merge, check History and Changes. A fast-forward merge may move the destination to an existing commit without creating a separate merge commit; divergent branches may produce a merge commit.
8. If Git reports **Merge Conflict Detected**, follow section 12.
9. Do not push until you have reviewed the result.

The **Status**, **Merge**, **Commits** and **Compare** tabs provide branch information; selecting a tab or comparing branches is not itself a merge. A merge does not automatically delete the source branch or publish anything.

## 12. Resolve merge conflicts

A conflict means Git cannot safely decide how to combine changes. It is not a reason to delete either branch.

Imagine both branches changed the first sentence of the same chapter. Git cannot know which sentence you prefer. You must choose or write a combined result.

### Open the conflict editor

1. On the Branches page, look for **Merge Conflict Detected** and the **Conflicted Files** list.
2. Click **Resolve…** beside the first conflicted file.
3. Read the three panels at the top and the editable **Resolved result** below.

| Panel | Meaning |
|---|---|
| Base (common ancestor) | The shared earlier version before the branches diverged. |
| Ours (current branch) | The destination branch you had checked out when you began the merge. |
| Theirs (incoming) | The source branch you selected to merge into the current branch. |
| Resolved result | The actual content that will be saved if you mark the file resolved. |

Ours and Theirs refer to branch roles, not necessarily who wrote the content. These definitions apply to the normal merge workflow described here.

### Choose or edit the result

| Button | Purpose |
|---|---|
| Use ours | Choose the current branch's version. |
| Use theirs | Choose the incoming branch's version. |
| Use both | Combine versions using the editor's offered result; review for duplicate or incompatible content. |
| Use base | Choose the common ancestor's version, potentially removing changes from both sides. |
| Reset | Reset the proposed resolution; review before using because manual edits may be lost. |

Do not assume any shortcut preserves every unrelated edit. Review the entire proposed result, including shared lines and formatting. You may type directly into Resolved result to produce the exact content you want.

Conflict markers look like this:

    <<<<<<< HEAD
    Current branch text
    =======
    Incoming branch text
    >>>>>>> source-branch

The markers are instructions for you, not intended document content. Remove them and retain or rewrite the desired text. The editor reports remaining marker lines. For example, to keep the current branch's sentence, click Use ours and verify the rest of the document remains correct.

### Finish the merge

1. Review the entire Resolved result and confirm there are no unwanted conflict markers.
2. Click **Mark resolved**. This saves and stages the resolved file.
3. Repeat for every conflicted file.
4. Review the staged result in **Changes** if necessary.
5. Return to **Branches**. **Continue merge** becomes available when all required conflicts are resolved.
6. Click Continue merge and confirm if prompted.
7. Open **History** and verify the resulting merge commit. Check Changes for remaining work and open the actual file if necessary.
8. Push only after reviewing the merge result and confirming publication is intended.

### Cancel instead of resolving

If you are not comfortable with the result, use **Abort merge…** on the Branches page and read the confirmation. Aborting attempts to return to the state before the merge; resolution edits made during the merge may be lost. Save any resolution text you want to keep separately first. Do not switch branches, discard arbitrary files or start another merge while the current merge is unresolved.

## 13. Edit files in the app

Open **Files** in the navigation strip. The left side has two tabs. **Files** is the explorer; **Search** finds text across the repository.

**Explorer.** Click a folder to open or close it and a file to open it in a tab. The letters on the right show Git status: M modified, A added, D deleted, U untracked, ! conflicted, and a dot on folders that contain changes. Hover a row for **Rename** (or press F2) and **Delete**. The icons at the top create a new file or folder and refresh the list. You can drag a file onto a folder to move it. Deleting asks for confirmation and moves the item into the app's own recovery folder instead of destroying it. Drag the thin bar beside the explorer to resize it; the **Toggle explorer** icon (or Ctrl+B) hides it.

**Editor.** Files open in tabs with line numbers, syntax colouring, code folding, a minimap, bracket matching, automatic indentation and multiple cursors (Alt+click). Ctrl+F finds in the file and Ctrl+H finds and replaces. A dot on a tab means unsaved changes. **Save** is Ctrl+S, **Save all** is Ctrl+Shift+S, and the undo and redo icons work as expected. Closing a tab with unsaved changes asks whether to save. The status bar shows the line and column, the file's encoding and line endings, and how much language help exists for that file type. Only JavaScript, TypeScript, JSON, CSS and HTML get built-in checks; other languages are coloured only, and "no problems shown" never means a file is error-free.

**Safety.** The editor never overwrites a file that changed on disk behind its back. If another program changes a file you have not edited, it reloads and tells you. If you have unsaved edits as well, a banner offers **Load the disk version** or **Keep my version**, and saving is refused until you choose. If the app or computer stops unexpectedly, edits you had not saved are kept; the next time you open Files a banner offers **Restore edits** or **Discard** for each file. Nothing is restored automatically.

**More editor tools.** The clock icon shows the file's history; pick a commit to read that version and **Load this version into the editor** (nothing is saved until you press Save, and Ctrl+Z goes back). The file-compare icon shows your saved file against the last commit. **Split editor right** and **Split editor down** show two groups of tabs; press the same button again to merge them. **Maximize editor** (Ctrl+Shift+M) hides everything except the editor and **Restore editor** brings it back.

**Markdown.** For .md files three buttons appear: editor only, editor with live preview, and preview only. The preview supports tables, task lists, code blocks, links, headings, and images stored in the repository (it shows images relative to the file). It works offline: pictures from web addresses are not fetched. Links to other files open them in a tab; web links open in your browser. Drag the bar between editor and preview to resize.

**Images.** PNG, JPEG, GIF, WebP, BMP, SVG and similar files open in a viewer with zoom, fit-to-window and actual-size controls.

**Search and replace across the repository.** In the Search tab type text, choose Match case, Whole word or Regex, and optionally limit it to file patterns such as *.ts. Click a result to jump to the line. **Replace…** lets you tick exactly which files to change and asks for confirmation. Files with unsaved edits in the editor must be saved or closed first. Review the result in Changes before committing.

**Layouts.** The icon at the right of the Files toolbar opens **Layouts**: **Reset to default**, **Save current layout as…** and your saved layouts. The app remembers explorer width, splits, preview mode, open tabs per repository and where each panel sits, and never restores a panel off-screen if your monitors have changed.

**Right-click menus.** Right-click almost anything in Files for its actions. *Explorer file or folder:* New File/Folder, Rename (F2), Delete (recoverable), Cut/Copy/Paste, Duplicate (never overwrites: it adds "copy" to the name), Open to the Side, Find in Folder, Open Terminal Here, Reveal in File Explorer, Copy Path, Copy Relative Path, File History, Stage/Unstage/Show in Changes. *Empty explorer space:* New File, New Folder, Paste, Refresh, Open Terminal. *Editor text:* Cut, Copy, Paste, Undo, Redo, Select All, Find, Replace, Format Selection, Go to Definition where the language supports it, Copy File Path, Command Palette. *Editor tab:* Close, Close Others, Close to the Right, Close All (asks once if there are unsaved edits), Save, Split, Copy Path, Reveal, File History. *Problems:* Go to, Copy Message, Copy Location; Quick Fix is greyed out with the reason because no language server is running. *Terminal:* Copy, Paste, Select All, Find, Clear, New/Split/Stop/Close.

**GitHub tab (browse without cloning).** *What:* a read-only view of the repository on GitHub. *When:* you want to read a file or check another branch that is not on this computer. *Changes:* nothing, on GitHub or on your disk; the app only reads. Open the **GitHub** tab beside Files and Search, choose a branch, click folders to go in and a file to read it. The banner says "read-only · not on this computer". Files over 1 MB and binary files are not shown (use **Open on GitHub**). It needs GitHub connected and a workspace with a GitHub remote; otherwise it explains what is missing. Editing always happens in your local copy under the Files tab.

**Editor settings.** See "Settings > Editor" below.

## 14. Release and repository management

**Create a repository.** In **Repositories**, use the create control. The one window offers: local only (creates a folder with Git, an optional README, .gitignore and licence on the branch name you choose), GitHub only, both together (create locally, create on GitHub and connect them), or from a GitHub template. New GitHub repositories default to Private. The app checks afterwards that the result is what you asked for (for example the visibility) and tells you if not. Nothing is published unless you chose a GitHub option.

**Change visibility.** In the repository's menu choose **Change visibility…**. You must confirm, the app reads the setting back from GitHub to prove it changed, and it explains in plain words if GitHub refuses (for example missing permission or an organisation policy).

**Rename a branch.** See "Rename a branch" in section 10: a visible button and right-click menu, a clear local-versus-GitHub explanation, independent outcomes and a typed confirmation for the GitHub part.

**Tags and releases.** In **Releases** the tag table shows, for every tag, whether it exists locally, on the remote or both, and whether they agree. You can fetch one tag, view its details, delete it locally, or delete it on the remote after typing its name to confirm. When creating a release choose the target from live remote branches, an existing tag, or a specific commit (the app verifies the commit and warns if it is not on the remote). "Latest" is unchecked and explained for drafts and pre-releases. Editing a release only enables **Save** after you change something.

**Notifications.** Messages disappear by themselves after a while (errors that need you stay). The bell icon keeps a history. GitHub token problems are explained in plain words; in Settings you can choose a fine-grained token (recommended) or a classic token and the app opens the matching GitHub page with the permissions to tick.

## 15. Terminal, Output and Problems

The bottom bar appears on the **Files**, **Environment** and **Code Testing** pages only; it is its own strip under the page, so it never covers what you are working on, and the page above shrinks and scrolls when you open it. Tasks and terminals keep running when you move to another page. It has **Terminal**, **Output** and **Problems** buttons. Each can be shown **docked** at the bottom (drag its top edge to resize), as a **floating window** you can move and resize (use the window icon in the panel's title bar), **in its own native window** (the arrow-out icon: a real window you can drag to another monitor; it shows the same sessions, remembers where you left it and returns to your main screen if that monitor is unplugged), or hidden. The same icon docks it again. Hiding or moving a panel never stops what is running in it. Where each panel sits is remembered.

- **Terminal** is a real terminal (a pseudo-console, ConPTY on Windows) drawn by xterm.js, so editors, pagers, `read` prompts, colours and Ctrl+C work like in any terminal. *Nothing starts until you press **Start terminal*** (or choose Open Terminal Here in the explorer). Choose PowerShell, Command Prompt or Git Bash, then **New** for more sessions (tabs), **Split** to see two side by side, **Find** to search the output, **Stop** to end a session and everything it started, and right-click for Copy, Paste, Select All, Clear and more. Ctrl+C copies when text is selected and interrupts otherwise. Closing the panel or moving it to another window does not end a session. *Permissions:* the shell runs with your own Windows permissions, exactly like a terminal you open yourself; the app does not elevate it.
- **Output** shows the results of tasks you ran from Code Testing or Environment: the command, its output, how long it took and its exit code, with **Cancel**.
- **Problems** lists errors and warnings it can read from task output (TypeScript, svelte-check, Rust, ESLint and similar formats). Click one to open the file. There is no background language server, so an empty list only means the tasks you ran reported nothing.

Output is cleaned of colour codes, and anything that looks like a token, password or Authorization header is replaced by [hidden]. Quitting the app ends any process it started.

## 16. Check the project's environment

Open **Environment**. It reads package.json, Cargo.toml, requirements.txt and pyproject.toml (up to three folders deep) and shows, for each project: the language, the package manager and how it was decided, the lockfile, whether packages are installed, and a table of direct dependencies with the version declared, the version locked and the version installed. Warnings explain problems such as a missing lockfile or packages that are declared but not installed. Opening this page runs nothing.

**Dependencies** are shown as an expandable tree. Rust workspaces are understood (members, shared workspace dependencies, build/dev/optional, target-specific) and each version comes from the lockfile entry that member actually uses, so two crates can correctly show two different versions of the same library. Expand a package to load what it depends on; use search, the production/dev/build filters and **only problems**; links open the manifest or lockfile.

**Toolchain.** The readiness banner and table list every tool this project needs (Git, Node, a package manager, Rust, MSVC build tools, WebView2, Python …) with one of these states: *ready*, *missing*, *installed but not on PATH*, *installed but not configured*, *wrong version*, *outdated*, *version unknown*, *check failed*, or *not required*. The app looks beyond PATH (standard install folders and the Windows registry), so a tool that is installed but invisible to PATH says exactly that. Per tool you can **Install**, **Update**, **Add to PATH**, **Locate…** (point at an existing install), **Verify** and **Rescan**. *Every action that changes your computer opens a confirmation window* showing the tool, the version the project needs, the version proposed, the official source, how it is installed, the exact command, the destination, whether it needs the network or administrator rights, what it will change and whether you must restart. Downloads come only from the official host and are checked against the publisher's SHA-256 before anything runs; nothing is downloaded or installed until you confirm. After an install the app re-checks the tool and tells you whether it worked. **Guided setup** walks missing tools in dependency order. Project dependency installs use locked modes (`npm ci`, `pnpm install --frozen-lockfile`, `yarn install --immutable`, `cargo fetch --locked`) and are blocked, with an explanation, until their prerequisites are ready. If something goes wrong, the Output panel has the full command output; nothing is rolled back automatically, and the confirmation window states what each step changes.

**Check tools** (the older button) is now the toolchain table above. **Install dependencies…** (or **Fetch crates…**) never runs by itself: it shows the exact command, the folder and what it will change, and only runs if you confirm. Its output appears in the Output panel and can be cancelled.

## 17. Run checks, tests and builds

Open **Code Testing**. Pick a working directory (or all detected projects). **Detected scripts** lists the scripts in package.json, common Cargo commands and Python tests, grouped as validation, testing, build, lint and other. **Run** starts one; the result (Passed, or Failed with the exit code) appears beside it and the output in the Output panel. Nothing runs until you press Run.

If a script cannot start because a program is missing, Code Testing says which prerequisite is not ready and offers **Open Environment**, where the same tool can be installed or located.

**My tasks.** **New task** saves a command you want to repeat: either a program with arguments or a shell command line, a working folder inside the repository, an optional time limit, and a "changes files, ask me first" box (such tasks always show a confirmation with the exact command). Tasks are stored with the application, not in your repository.

**Sequences.** A sequence runs tasks in order, stopping at the first failure if you leave that ticked. **Pre-release validation…** builds an editable sequence from the validation, test and build scripts it found; edit the steps, then **Run sequence**. Each step shows pending, running, passed, failed or skipped, and a summary line at the end.

## 17a. Settings > Editor

Open **Settings > Editor**. Changes apply to open files at once and are saved on this computer. *Font*: choose a common monospace font (the app does not ship fonts; one that is not installed is marked and falls back to the next in the list) or type your own font stack; size 8-40; ligatures. *Indentation*: tab size 1-16 and spaces-or-tabs. *Display*: word wrap, line numbers (on/relative/off), whitespace markers, minimap, coloured brackets, smooth scrolling. *Behaviour*: format on save and on paste (only for languages that have a formatter; others are saved unchanged). *Theme*: Cindrix Dark, Cindrix Light, High Contrast, Classic Dark, plus themes from your extensions. *Keyboard shortcuts*: press **Change** beside a command and press the new keys; a shortcut must include Ctrl or Alt (or be a function key) so typing text never triggers it; a shortcut already used by another command is refused and the message names it; the small arrow resets one shortcut, **Reset all editor settings** resets everything. Values outside the allowed range are corrected when saved.

**Extensions.** An extension is a small folder of settings, not a program: colour themes, file-type associations (for example `.notes` as Markdown) and snippets. **Open extensions folder** shows where to put one; each folder needs a `cindrix-extension.json` that declares a permissive licence (MIT, Apache-2.0, BSD, ISC, MPL-2.0, CC0, Unlicense, 0BSD, Zlib). **Rescan** reloads. An extension with a missing or unsuitable licence, executable entry points or unsupported contents is *not* loaded and the reason is shown. Nothing from an extension is ever run, and nothing is downloaded. The full format and the list of what is unsupported (language servers, marketplace, extension code) is in [docs/LANGUAGE-AND-EXTENSION-ARCHITECTURE.md](docs/LANGUAGE-AND-EXTENSION-ARCHITECTURE.md). Editing support level per language is shown in the editor's status bar.

## 18. Everyday workflow

For normal work on a project:

1. Open Cindrix and select the correct repository.
2. Verify the active branch.
3. Fetch; if behind, preserve local work and pull when ready.
4. Edit and save files using your editor.
5. Open Changes, review the diff and stage intended files.
6. Enter a commit message and click Commit Locally.
7. Review History.
8. Push when you want to publish.

For experimental work, create and switch to a separate branch before editing. Merge it back only when ready. You can perform local editing, staging, committing, history and branch operations offline. Online operations require a connection. Closing the application does not automatically push your commits.

## 19. Troubleshooting

| Problem | What to do |
|---|---|
| Commit Locally is grayed out | Stage at least one change and enter a nonempty commit message. Check for an unresolved operation. |
| My file does not appear in Changes | Save it in the external editor; verify the mapped folder and branch, refresh, and check whether the file is ignored or unchanged. |
| I selected a branch but my files did not change | Click Switch To and verify the active branch in the header. |
| Switch To is grayed out | Check whether the selected branch is already active or an operation blocks switching. |
| Merge button is grayed out | Select a different source branch from the active destination and check for an existing merge or other blocking state. |
| Continue merge is grayed out | Resolve and mark every conflicted file before continuing. |
| Push is unavailable or rejected | Check connectivity, upstream, remote identity, token Contents write permission, branch protection and whether remote history advanced. |
| Push says offline but GitHub is connected | The current build can mislabel permission errors as network failures. Check Git transport and token permissions before retrying. |
| Repository list is missing a private repo | Refresh, check account/resource owner, token repository selection, expiration and organization approval. |
| API connected but Git operations fail | Test Git transport separately; API and native Git authentication are distinct. |
| GitHub account appears disconnected after replacing the build | Refresh GitHub Connection to recover a valid stored credential. Check Windows Credential Manager without exposing the secret. Remap local repositories if settings were lost. |
| Diff panel flashes periodically | A known usability issue is under investigation. Do not repeat a commit or discard because a panel refreshes. |
| Counts or file list look stale | Wait for refresh or refresh manually; Fetch is needed to update remote tracking information. |
| No upstream | Normal for an unpublished local branch. Publish explicitly or set the correct upstream if intended. |
| I made a mistake in a committed file | Restore the file or revert the relevant commit rather than rewriting history. |
| I cannot find my unsaved edits | Git only sees saved files. Check your editor's recovery features and backups. |
| I accidentally deleted an untracked file | Git may not have a copy. Check backups and available Windows recovery options. |

When asking for help, provide the operation, repository/branch name if safe, exact error and screenshot with secrets hidden. Never share a token.

## 20. Other features and project documentation

Round-2 records: [docs/OWNER-ACCEPTANCE-FINDINGS.md](docs/OWNER-ACCEPTANCE-FINDINGS.md) (R2-01 to R2-13), [docs/LANGUAGE-AND-EXTENSION-ARCHITECTURE.md](docs/LANGUAGE-AND-EXTENSION-ARCHITECTURE.md), [docs/ACCEPTANCE-MATRIX.md](docs/ACCEPTANCE-MATRIX.md) and [docs/REQUIREMENTS-REGISTER.md](docs/REQUIREMENTS-REGISTER.md).

**Not built yet (do not expect these):**
- A full terminal emulator. The Terminal is line based; full-screen programs do not work.
- Panels as separate operating-system windows or on a second monitor. Floating panels stay inside the app window.
- Language servers and extensions. Only the built-in JavaScript, TypeScript, JSON, CSS and HTML checks exist; Svelte files are coloured as HTML.
- Pagination or PDF export for Markdown, and downloading release assets into a document.
- Remote (GitHub-only) file browsing without a local copy.
- Automatic update checks. The app never contacts the internet on its own.

**Verified only against a test double.** Creating GitHub repositories, changing visibility and renaming a branch on GitHub were exercised against a simulated GitHub, not the real service. Try them first on a disposable repository you do not mind deleting.

**Needs your own testing on your computer.** Token handling with your real GitHub token, the packaged window launching maximized on your monitor setup, and the Windows console-window fix. The acceptance matrix lists the exact status of each.

Developer and project references (not required to operate the application):
- [Original project overview, preserved verbatim](docs/ORIGINAL-README.md) — historical status and development direction.
- [Original functional specification](docs/SOURCE-CONTROL-SPECIFICATION.md)
- [Approved integrated development expansion](docs/INTEGRATED-DEVELOPMENT-SPECIFICATION.md)
- [Design](docs/DESIGN.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Acceptance matrix](docs/ACCEPTANCE-MATRIX.md)
- [Interface architecture amendment and placement log](docs/INTERFACE-ARCHITECTURE-AMENDMENT.md)
- [IDE component decisions and licences](docs/IDE-DONOR-ASSESSMENT.md)
- [Requirements register and development log](docs/REQUIREMENTS-REGISTER.md)
- [Testing resources and cleanup procedure](docs/TEST-RESOURCES.md)
- [Owner acceptance findings](docs/OWNER-ACCEPTANCE-FINDINGS.md)

Maintainers: update this root guide whenever a user-facing workflow changes. Use actual shipped control labels, explain prerequisites and consequences, and distinguish verified operations from planned functionality. Keep the guide usable by someone who has never used Git.
