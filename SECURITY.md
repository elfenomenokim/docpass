# Security policy

## Supported versions

Security fixes go into the latest release. Upgrade before reporting, in case the problem is already fixed.

| Version | Supported |
| --- | --- |
| 0.1.x | Yes |

## Reporting a vulnerability

Report it privately, not in a public issue: use the
[Report a vulnerability](https://github.com/elfenomenokim/docpass/security/advisories/new) form on the repository's
Security tab.

Include the command, the version (`docpass --version`), your system, and what an attacker could do with the result.
Never attach a real document or a real password: make a small file that shows the problem. You get a reply within a few
days, and you hear when a fix is out. Say how you want to be credited if you want a name in the release note.

## In scope

- A password in output, in an error message, in a file, or in the environment of another program.
- A new file that is said to be locked but opens without the password, or is locked with weaker encryption than the
  README names.
- A source file that was changed, or an existing file that was replaced.
- An unlocked copy that other users of the computer can read although they cannot read the source (macOS and Linux).
- A crafted file that makes docpass crash, use memory without limit, or write outside the chosen folder.

## Out of scope

- docpass opens a file for someone who has the right password. That is its purpose.
- docpass removes limits on printing or editing from a file that opens without a password. Every reader can already show
  such a file, and the limits are a request to the reader, not a protection.
- A password given with `--password` shows in the process list while the program runs. The README says so and offers
  `--password-file`.
- The weakness of old formats: RC4 in old PDF, xls and doc files can be broken without the password. docpass opens them
  and does not write them.
- Finding a lost password.
