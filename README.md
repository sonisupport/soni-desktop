# Soni Desktop

Build recipe for the Soni Desktop app, the remote help app that Soni Interiors uses for its own computers.
It is not sold, and there is no support for people outside Soni Interiors.

## What is in here

- `brand/apply-brand.py` turns a clean checkout of the free base program into the Soni Desktop source: name, icons, server settings and links.
- `brand/changes.py` and `brand/extra/` hold our own changes: the live connection light, one list with all permissions, PowerShell buttons, clear messages, no window on the other computer when somebody connects to it, an access code for the panel, updates for Windows computers from the panel, a link for somebody who forgot the password, recordings of visits when the panel asks for them, printing on the printer next to the visitor, and "Sign out" and "Switch user" in the menu of a visit.
- `troubleshooter/` is the Soni Desktop Troubleshooter for Windows. It finds and repairs problems.
- `brand/apply-plugins.py` puts the name into two building blocks that a build downloads. It also repairs a fault in the window library: on Windows a closed window could come back empty.
- `ci/versions.env` holds the exact version of the base program, and its name and download addresses. They are in no other file. It also holds our own version number.
- `.github/workflows/build.yml` builds the Windows and Mac apps.
- `ci/linux/` builds the Linux package.
- `ci/sign-update.py` signs a Windows installer. An installed app takes an update only with this signature, and only when its build number is higher. The build number is the time of the last change in this repository.

The base program is downloaded from its own project during a build. Its copyright notices stay in place.

## Build it yourself

The server settings are not in this repository. Put your own in a repository secret named `SONI_SETTINGS`, one per line:

```
SONI_ID_SERVER=id.example.com
SONI_RELAY_SERVER=id.example.com
SONI_API_SERVER=https://api.example.com
SONI_SERVER_KEY=public key of your server
```

For updates, make your own key with `python ci/sign-update.py new-key <file>` and put the public half that it prints into `OUR_KEY` in `brand/extra/src/updater/soni.rs`. Keep the file private.

Then start the workflow "Build Soni Desktop". To only get the changed source, set the same names in your shell and run:

```
bash ci/get-source.sh soni-desktop-source
```

## Licence

Copyright (C) Purslane Tech Pte. Ltd. and its contributors. Modified by Soni Interiors, December 2026.
Free software under the GNU Affero General Public License, version 3, without any warranty. See `LICENCE`.
