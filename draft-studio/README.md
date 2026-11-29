# DB2 Draft Studio

Standalone static workspace for preparing item, event, shop, and image drafts before transferring reviewed data into the live admin. It has no API client, network calls, credentials, or server connection. Host this directory on a separate static subdomain and add a DNS CNAME/A record at the domain provider.

This is a staging-only data scratchpad. Import/export compatibility with the live server must be implemented and reviewed separately before applying any draft to production.

`client-preview.html` opens a visual event-only client mock. It uses the ENG item catalog/icons and screenshot-derived event examples. Source selector provides available Global and X7 China gameplay screenshots for comparison; neither has a verified event calendar snapshot in the workspace, so those are clearly labeled reference media rather than presented as exact event data. Preview actions are illustrative only.
