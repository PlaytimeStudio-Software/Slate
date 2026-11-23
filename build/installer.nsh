!macro customHeader
  BrandingText "${PRODUCT_NAME} ${VERSION}  |  Playtime Studio  |  Proprietary and confidential"
!macroend

!macro customWelcomePage
  !define MUI_WELCOMEPAGE_TITLE "Welcome to ${PRODUCT_NAME} ${VERSION}"
  !define MUI_WELCOMEPAGE_TEXT "${PRODUCT_NAME} is Playtime Studio's own screenwriting application for writing, planning, revising and preparing film and television scripts for production.$\r$\n$\r$\nThis software is proprietary and confidential. It is for Playtime Studio staff and people the studio has authorized. Do not copy it or pass this installer on.$\r$\n$\r$\nSetup will install ${PRODUCT_NAME} on this computer, or update the copy that is already here. Your scripts, notes and settings are kept.$\r$\n$\r$\nClick Next to continue."
  !insertmacro MUI_PAGE_WELCOME
!macroend
