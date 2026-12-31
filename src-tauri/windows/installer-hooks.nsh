!macro NSIS_HOOK_PREUNINSTALL
  ; Keep both current data and pre-release data under the original bundle ID.
  StrCpy $DeleteAppDataCheckboxState 0
!macroend
