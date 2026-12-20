# Session operations

A collaboration agent is a worker within the current session. A desktop thread is
a separate app session: report one as created only when the app's thread-creation
tool returns its identifier. If that capability is unavailable, say so and name
any collaboration worker as such.

Inventory reference checkouts by immediate children of `.references/`, then compare
them with `.references/README.md`. Recursive file listings include upstream source
trees and can overwhelm the session context.

<a id="rule-34"></a>

### Standalone Codex reviews

Use the authorized review command with the project's normal approvals and a
read-only sandbox. If a review cannot read the checkout, report the failing
operation and keep the restrictions in place.

On Windows, a standalone CLI launched from Codex desktop can inherit
`CODEX_WINDOWS_REGISTERED_CORE` without its provisioning service. For that
child only, omit that marker from the launch environment. In PowerShell 7
use `$startInfo.Environment.Remove("CODEX_WINDOWS_REGISTERED_CORE")` on the
child's `ProcessStartInfo` with `UseShellExecute = $false`. Preserve the
original argument list and every other setting. Verify a known read succeeds
and a disposable write is denied under `codex sandbox -P :read-only` before
dispatch and after CLI or desktop upgrades.

This applies to manual standalone review launches. The tkt CLI, plugin
inventory and release catalog checks do not launch review agents.
