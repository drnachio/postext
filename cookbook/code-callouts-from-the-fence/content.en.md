---
title: "Relay Operations Handbook"
subtitle: "Running the notification service on a single host"
author: "Platform team"
---

# Deploying a release {kicker="Chapter 3" lead="The configuration file, the deploy script and the checks after a release, each printed exactly as it lives on the server."}

Relay sends the email and push notifications of the shop. It runs as one process on one host, behind the load balancer, and reads its settings from a single JSON file. A release is a tarball built by the pipeline; putting it live takes one script and about forty seconds. Copy any listing of this chapter into a terminal or an editor and it works as it does on the host: the numbered squares are not part of the files.

## The configuration file

The file lives at `/etc/relay/config.json` and is owned by root. The deploy script copies it into each release, so a change to the file takes effect at the next deploy, not before.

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
2. No password in the address: the database trusts the host's certificate.
3. Eight connections serve four workers and the web handlers. Keep it under twelve.
4. One worker per CPU core; each renders a message and hands it to a gateway.
5. Waits 2, 4 and 8 seconds between attempts; after the fifth, the message is dropped.

:::paragraphs{style="resume"}
The two values operators change most are the pool :conum[3]{of="lst:config"} and the worker count :conum[4]{of="lst:config"}. Change them together: every worker holds a connection while it renders, so the pool must stay at least twice the number of workers.
:::

## The deploy script

The script takes the version number as its only argument. It unpacks the release beside the running one, switches a symbolic link and restarts the service, so a failed release can be undone by pointing the link back.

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

1. Stops at the first command that fails, at an unset variable and at a failure inside a pipe. Without this line a failed migration would still restart the service.
2. The argument is the version, `2.4.1`, never the file name.
3. These three lines prepare the release without touching the running one: unpack it, copy the configuration in, and run the database migrations against it.
4. The switch itself. `-n` replaces the link instead of creating a new one inside the old release.
5. Asks the health endpoint up to five times. A non-zero exit here means the release is live but not answering: roll back.

:::paragraphs{style="resume"}
If :conum[3]{of="lst:deploy"} fails, nothing has changed yet: the old release is still linked and still running. Fix the cause and run the script again with the same version; it unpacks over the half-made directory. If :conum[5]{of="lst:deploy"} fails, the new release is linked but not healthy: go straight to the rollback at the end of this chapter.
:::

## Checking the release

After the script returns, two commands confirm that the right release is running. The session below is what a good deploy prints.

```console {#lst:check callouts="1,2,4,5-6" title="Terminal"}
$ sudo ./deploy.sh 2.4.1
$ systemctl show relay -p ActiveState -p ActiveEnterTimestamp
ActiveState=active
ActiveEnterTimestamp=Tue 2026-12-08 09:14:02 UTC
$ readlink /srv/relay/current
/srv/relay/releases/relay-2.4.1
```

1. A good deploy prints nothing, because `curl -fsS` keeps quiet on success.
2. Asks systemd for two properties of the service instead of its whole status.
3. The time must be the time of this deploy. An older time means the restart did not happen.
4. The link names the version that was asked for.

## Rolling back

To undo a release, point the link at the previous one and restart the service. No script does this on purpose: a rollback happens when something is already wrong, and three typed commands are easier to follow than a script that may share the fault.

```console {#lst:rollback callouts="2,4,5" title="Terminal"}
$ cd /srv/relay
$ ls releases
relay-2.4.0  relay-2.4.1
$ sudo ln -sfn releases/relay-2.4.0 current
$ sudo systemctl restart relay
```

1. The releases are kept side by side; the newest is the last in the list.
2. The same switch as in the deploy script, pointed one release back.
3. Restarting loads the old code with the old configuration file of its own directory.

:::paragraphs{style="resume"}
The migrations of the newer release stay in the database, which is why every migration of Relay must work with the version before it. Check that before you merge one, not during a rollback.
:::
