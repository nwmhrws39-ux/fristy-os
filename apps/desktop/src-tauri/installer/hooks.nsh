; FRISTY OS installer hooks (Tauri NSIS).
; Clean uninstall: restore every Windows setting FRISTY changed BEFORE files
; are removed, remove FRISTY context-menu verbs and the autostart entry.

!macro NSIS_HOOK_PREINSTALL
  ; Stop a running instance gracefully so files can be replaced.
  nsExec::Exec '"$INSTDIR\FristyOS.exe" --quit'
!macroend

!macro NSIS_HOOK_POSTINSTALL
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DetailPrint "Restoring original Windows settings..."
  nsExec::ExecToLog '"$INSTDIR\FristyOS.exe" --uninstall-cleanup'
  ; Belt and braces: if the app could not run, make sure Explorer's taskbar is visible.
  nsExec::Exec '"$INSTDIR\FristyWatchdog.exe" --show-taskbar'
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "FRISTY OS"
  DeleteRegKey HKCU "Software\Classes\*\shell\FRISTY.open-terminal"
  DeleteRegKey HKCU "Software\Classes\*\shell\FRISTY.copy-path"
  DeleteRegKey HKCU "Software\Classes\*\shell\FRISTY.scan"
  DeleteRegKey HKCU "Software\Classes\*\shell\FRISTY.analyze"
  DeleteRegKey HKCU "Software\Classes\*\shell\FRISTY.compress"
  DeleteRegKey HKCU "Software\Classes\*\shell\FRISTY.to-png"
  DeleteRegKey HKCU "Software\Classes\*\shell\FRISTY.move-docs"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\FRISTY.open-terminal"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\FRISTY.copy-path"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\FRISTY.scan"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\FRISTY.compress"
  DeleteRegKey HKCU "Software\Classes\Directory\Background\shell\FRISTY.open-terminal"
  DeleteRegKey HKCU "Software\Classes\Directory\Background\shell\FRISTY.open-fristy"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
!macroend
