---
title: "The Ostler Handbook"
subtitle: "Running a small task queue in production"
author: "The Ostler contributors"
---

# Workers, queues, and the jobs between them {kicker="CHAPTER 3" topics="The configuration file · Writing a task · Watching the queues · Writing for this handbook"}

Ostler stores pending jobs in a database and dispatches them to worker processes until each job succeeds or exhausts its retries. This chapter walks through the configuration file, builds a task that emails an order receipt, and shows two ways to inspect live queues.

## The configuration file

Ostler looks for `ostler.toml` in the working directory and falls back to `/etc/ostler`. Listing 3.1 configures a small shop that sends transactional mail and compiles a nightly report. Each table under `[queues]` defines one queue.

```toml {#lst:config title="Listing 3.1 · ostler.toml"}
[server]
listen = "127.0.0.1:7400"               # <1>

[queues.mail]
workers = 4                             # <2>
retry_limit = 5
backoff = { base = "2s", max = "10m" }  # <3> <4>

[queues.reports]
workers = 1                             # <5>
schedule = "0 3 * * *"
```

1. Bind address for the server and status page. Keep it on loopback behind a reverse proxy.
2. Four workers pull from this queue concurrently; mail is slow over the network and light on CPU.
3. The first retry waits two seconds, and each subsequent delay doubles.
4. No delay exceeds ten minutes, regardless of how many attempts remain.
5. A single worker ensures two nightly reports never write to the same file at once.

:::paragraphs{style="resume"}
A job that fails `retry_limit` times is never silently dropped: it moves to the `dead` state and waits for an operator to replay it. Together, the backoff bounds in :conum[3]{of="lst:config"} and :conum[4]{of="lst:config"} stretch five retries across roughly forty minutes before a job is marked dead.
:::

## Writing a task

A task is an ordinary Python function wrapped in a decorator. When a worker picks up a job, it invokes the function with the arguments stored in the job payload.

```python {#lst:task title="Listing 3.2 · shop/tasks.py"}
@task(queue="mail", retry=Retry(limit=5))  # <1>
def send_receipt(order_id: int) -> None:
    order = Order.load(order_id)           # <2>
    if order.receipt_sent:
        return                             # <3>
    mailer.send(order.email, render(order))
    order.mark_receipt_sent()              # <4>
```

1. The decorator routes the task to a queue and overrides its default retry limit.
2. The job stores only the order ID, so every attempt reads the latest database row.
3. Checking this flag stops a retry from emailing the customer twice.
4. Recorded after delivery succeeds: a duplicate receipt beats a missing one.

## Watching the queues

Every job is a row in `ostler_jobs`, so any SQL client can inspect queue health. Listing 3.3 summarizes jobs enqueued over the past hour by queue and state.

```sql {title="Listing 3.3 · Jobs of the last hour"}
SELECT queue, state, count(*) AS jobs           -- <.>
FROM ostler_jobs
WHERE enqueued_at > now() - interval '1 hour'   -- <.>
GROUP BY queue, state
ORDER BY queue, state;                          -- <.>
```

1. Queues with no activity during the last hour are omitted from the result.
2. `enqueued_at` is indexed, so the query scans only recent rows.
3. Sorting by state places `dead` ahead of `done`, surfacing failures first.

The built-in status page displays the same counts. Its HTML template uses double-brace placeholders and can be overridden per deployment.

```html {title="Listing 3.4 · templates/queue.html"}
<section class="queue">
  <h2>{{ queue.name }}</h2>
  <meter value="{{ queue.busy }}"
         max="{{ queue.workers }}"></meter>   <!--1-->
  <p>{{ queue.dead }} dead this hour</p>      <!--2-->
  <a href="retry/{{ queue.name }}">Retry</a>  <!--3-->
</section>
```

1. The meter fills as workers claim jobs; a full bar signals a saturated queue.
2. Only dead jobs appear here; a job still backing off has not failed permanently.
3. Retries every dead job in the queue after prompting the operator to confirm.

## Writing for this handbook

This handbook is authored in AsciiDoc, so any pull request that edits a code listing must keep its callouts in sync. A callout places a marker inside the language's trailing comment, and the ordered notes right below explain each number in turn. Listing 3.5 shows the AsciiDoc source for :conum[1]{of="lst:task"} and :conum[2]{of="lst:task"} from Listing 3.2:

```asciidoc {title="Listing 3.5 · tasks.adoc"}
[source,python]
----
@task(queue="mail", retry=Retry(limit=5))  # \<1>
def send_receipt(order_id: int) -> None:
    order = Order.load(order_id)           # \<2>
----
<1> The decorator routes the task to a queue.
<2> Each attempt loads the latest order row.
```

:::paragraphs{style="resume"}
Use `<.>` instead of explicit digits while a listing is still in flux: the build numbers each marker in sequence, provided the notes follow the same order. Never paste a literal circled digit into source code—anyone copying the listing would paste invalid syntax straight into a program.
:::
