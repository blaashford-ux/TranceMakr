; An open Claude keeps the connector running, which would block replacing it.
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec "taskkill /F /IM trancemakr-bridge.exe"
  Pop $0
!macroend
