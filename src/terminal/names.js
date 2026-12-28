const NAMES = { pwsh: 'PowerShell', powershell: 'Windows PowerShell', bash: 'Bash', zsh: 'Zsh', fish: 'fish', nu: 'Nushell', ksh: 'KornShell', sh: 'sh', cmd: 'cmd' }

/** What people call a shell that src-tauri/src/terminal knows, see shells.rs there. In Windows, bash comes with Git. */
export const nameOf = (shell, onWindows) => (onWindows && shell === 'bash' ? 'Git Bash' : (NAMES[shell] ?? shell))
