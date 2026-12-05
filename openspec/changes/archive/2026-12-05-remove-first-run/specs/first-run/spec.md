## REMOVED Requirements

### Requirement: The first run asks three questions beside the running scan
**Reason**: The owner wants the source list and its toggles from the first launch.
**Migration**: None. Expert mode and cookies to keep are set in Settings.

### Requirement: Answers apply at once and are remembered
**Reason**: There are no first-run answers any more.
**Migration**: `general.first_run_done` and `general.main_browser` are dropped; files that carry them still load.

### Requirement: The browser question offers the browsers the scan found
**Reason**: The browser question is gone, and with it the main browser setting.
**Migration**: Browsers are listed in catalog order.

### Requirement: Keeping the owner signed in opens the cookie picker
**Reason**: The sign-in question is gone.
**Migration**: Settings → *Cookies to keep* holds the same picker.
