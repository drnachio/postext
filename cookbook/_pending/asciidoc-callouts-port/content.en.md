---
title: "The Ostler Handbook"
subtitle: "Running a small task queue in production"
author: "The Ostler contributors"
---

# Workers, queues and the jobs between them {kicker="CHAPTER 3" topics="The configuration file · Writing a task · Watching the queues · Writing for this handbook"}

Ostler keeps a list of jobs in a database and hands them to worker processes until each job has run or has failed too often. This chapter goes through the configuration file, writes a task that sends a receipt by email, and shows two ways to see what the queues are doing.

## The configuration file

Ostler looks for `ostler.toml` in the working directory, then in `/etc/ostler`. Listing 3.1 is the file of a shop that sends mail and builds a nightly report. Each table under `[queues]` is one queue.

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

1. The address of the server and its status page. Keep it on the loopback interface and put a proxy in front of it.
2. Four processes take jobs from this queue at once. Mail is slow to send and cheap to run.
3. The first retry waits two seconds, and each wait doubles the last.
4. No wait is longer than ten minutes, however many attempts a job makes.
5. One worker: two reports never write the same file at once.

:::paragraphs{style="resume"}
A job that fails `retry_limit` times is not deleted: it moves to the state `dead` and waits there for someone to retry it. The waits of :conum[3]{of="lst:config"} and :conum[4]{of="lst:config"} add up to about forty minutes before that happens.
:::

## Writing a task

A task is a Python function with a decorator. The worker calls it with the arguments stored in the job.

```python {#lst:task title="Listing 3.2 · shop/tasks.py"}
@task(queue="mail", retry=Retry(limit=5))  # <1>
def send_receipt(order_id: int) -> None:
    order = Order.load(order_id)           # <2>
    if order.receipt_sent:
        return                             # <3>
    mailer.send(order.email, render(order))
    order.mark_receipt_sent()              # <4>
```

1. The decorator names the queue and sets this task's own retry limit.
2. The job stores the order's number, so each attempt reads the order as it is now.
3. A retry after a send that worked would mail the customer twice. The flag stops it.
4. Set after the mail has gone: a second receipt is the lesser fault.

## Watching the queues

Every job is a row in the table `ostler_jobs`, so any SQL client can count them. Listing 3.3 counts the jobs of the last hour by queue and state.

```sql {title="Listing 3.3 · Jobs of the last hour"}
SELECT queue, state, count(*) AS jobs           -- <.>
FROM ostler_jobs
WHERE enqueued_at > now() - interval '1 hour'   -- <.>
GROUP BY queue, state
ORDER BY queue, state;                          -- <.>
```

1. A queue with no jobs in the last hour does not appear at all.
2. `enqueued_at` has an index; the query reads only the newest rows.
3. Sorting by state puts `dead` before `done`, which is the row to read first.

The status page shows the same counts. Its template is HTML with placeholders in double braces, and a deployment can replace it.

```html {title="Listing 3.4 · templates/queue.html"}
<section class="queue">
  <h2>{{ queue.name }}</h2>
  <meter value="{{ queue.busy }}"
         max="{{ queue.workers }}"></meter>   <!--1-->
  <p>{{ queue.dead }} dead this hour</p>      <!--2-->
  <a href="retry/{{ queue.name }}">Retry</a>  <!--3-->
</section>
```

1. The meter fills as workers take jobs; a full one means the queue is behind.
2. Only dead jobs are counted here. A job that is still retrying is not a fault yet.
3. The link retries every dead job of the queue. It asks for confirmation first.

## Writing for this handbook

The handbook is written in AsciiDoc, and a pull request that changes a listing must update its callouts too. A callout is a number at the end of a line, inside the language's comment; the lines after the block explain each number. This is the source of Listing 3.2, cut short:

```asciidoc {title="Listing 3.5 · tasks.adoc"}
[source,python]
----
@task(queue="mail", retry=Retry(limit=5))  # \<1>
def send_receipt(order_id: int) -> None:
    order = Order.load(order_id)           # \<2>
----
<1> The decorator names the queue.
<2> The task reads the order afresh.
```

:::paragraphs{style="resume"}
Write `<.>` instead of a number when a listing is still changing: the build numbers the markers in order, and the list must keep the same order. Never type a circled digit into the code: a reader who copies the listing would paste it into a program.
:::
