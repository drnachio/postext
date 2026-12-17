---
title: "Relay Operations Handbook"
subtitle: "Running the notification service on a single host"
author: "Platform team"
---

# Deploying a release {kicker="Chapter 3" lead="The configuration file, the deploy script, and the post-release checks—each printed exactly as it runs on the server."}

Relay sends the store's email and push notifications. It runs as a single process on one host behind the load balancer, reading its settings from one JSON file. Each release is a tarball built by the pipeline; putting it live takes one script and roughly forty seconds. Copy any listing in this chapter into a terminal or an editor and it works as it does on the host—the numbered squares are not part of the files.

## The configuration file

The file lives at `/etc/relay/config.json` and is owned by `root`. The deploy script copies it into each release, so edits take effect on the next deploy, never before.

```json {#lst:config callouts="3,5,6,10,11" title="/etc/relay/config.json"}
{
  "service": "relay",
  "listen": "127.0.0.1:8080",
  "database": {
    "url": "postgres://relay@db1.internal/relay",
    "pool": 8,
    "timeoutMs": 5000
  },
  "queue": {
    "workers": 4,
    "retry": { "attempts": 5, "backoffMs": 2000 }
  },
  "logLevel": "info"
}
```

1. Loopback only: the load balancer reaches Relay through the local proxy.
2. No password in the URL: the database authenticates the host's certificate.
3. Eight connections serve four workers and the web handlers; keep it under twelve.
4. One worker per CPU core; each renders a message and hands it to a gateway.
5. Waits 2, 4, 8, and 16 seconds between tries; drops the message after five.

:::paragraphs{style="resume"}
The two settings operators tune most often are the pool :conum[3]{of="lst:config"} and the worker count :conum[4]{of="lst:config"}. Change them together: every worker holds a connection while rendering, so the pool must stay at least twice the worker count.
:::

## The deploy script

The script takes the release version as its sole argument. It unpacks the new release beside the running one, flips a symbolic link, and restarts the service, so a bad release can be undone by pointing the link back.

```bash {#lst:deploy callouts="2,4,7-9,11,13" title="deploy.sh"}
#!/usr/bin/env bash
set -euo pipefail

RELEASE="relay-$1"
TARGET=/srv/relay/releases/$RELEASE

tar -xzf "dist/$RELEASE.tar.gz" -C /srv/relay/releases
cp /etc/relay/config.json "$TARGET/config.json"
"$TARGET/bin/relay" migrate "$TARGET/config.json"

ln -sfn "$TARGET" /srv/relay/current
systemctl restart relay
curl -fsS --retry 5 http://127.0.0.1:8080/health
```

1. Exits on any failed command, unset variable, or broken pipeline. Without this line, a failed migration would still restart the service.
2. The argument is the bare version, `2.4.1`, never the archive file name.
3. These three lines stage the release without touching the running one: unpack the archive, copy the configuration, and run database migrations.
4. The cutover itself. `-n` replaces the symlink instead of nesting a new one inside the old release.
5. Polls the health endpoint up to five times. A non-zero exit here means the release is live but unresponsive—roll back.

:::paragraphs{style="resume"}
If :conum[3]{of="lst:deploy"} fails, nothing has switched yet: the old release is still linked and serving traffic. Fix the cause and re-run the script with the same version; it unpacks over the incomplete directory. If :conum[5]{of="lst:deploy"} fails, the new release is linked but unhealthy: jump straight to the rollback procedure at the end of this chapter.
:::

## Checking the release

Once the script exits, two commands confirm that the intended release is active. The session below shows a clean deploy.

```console {#lst:check callouts="1,2,4,5-6" title="Terminal"}
$ sudo ./deploy.sh 2.4.1
$ systemctl show relay -p ActiveState -p ActiveEnterTimestamp
ActiveState=active
ActiveEnterTimestamp=Tue 2026-12-08 09:14:02 UTC
$ readlink /srv/relay/current
/srv/relay/releases/relay-2.4.1
```

1. A clean deploy prints nothing, because `curl -fsS` stays silent on success.
2. Queries `systemd` for two service properties instead of its full status output.
3. The timestamp must match this deploy; an older time means the restart never ran.
4. The symlink points to the exact version you deployed.

## Rolling back

To undo a release, point the symlink at the previous version and restart the service. This step is deliberately unscripted: rollbacks happen when something is already broken, and three typed commands are safer to verify than a script that might share the fault.

```console {#lst:rollback callouts="2,4,5" title="Terminal"}
$ cd /srv/relay
$ ls releases
relay-2.4.0  relay-2.4.1
$ sudo ln -sfn releases/relay-2.4.0 current
$ sudo systemctl restart relay
```

1. Releases live side by side; the newest appears last in the listing.
2. The same symlink flip as in `deploy.sh`, aimed one release back.
3. Restarting loads the previous binary together with its own release's configuration file.

:::paragraphs{style="resume"}
Migrations from the newer release remain in the database, which is why every Relay migration must stay backward-compatible with the previous version. Verify that before you merge, never during a rollback.
:::
