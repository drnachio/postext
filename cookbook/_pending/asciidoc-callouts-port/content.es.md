---
title: "Manual de Ostler"
subtitle: "Una cola de tareas pequeña en producción"
author: "Los colaboradores de Ostler"
---

# Workers, colas y los trabajos que van entre ellos {kicker="CAPÍTULO 3" topics="El archivo de configuración · Escribir una tarea · Vigilar las colas · Escribir para este manual"}

Ostler guarda una lista de trabajos en una base de datos y se los pasa a procesos *worker* hasta que cada trabajo se ha ejecutado o ha fallado demasiadas veces. Este capítulo recorre el archivo de configuración, escribe una tarea que envía un recibo por correo y muestra dos formas de ver qué hacen las colas.

## El archivo de configuración

Ostler busca `ostler.toml` en el directorio de trabajo y después en `/etc/ostler`. El listado 3.1 es el archivo de una tienda que envía correo y genera un informe cada noche. Cada tabla bajo `[queues]` es una cola.

```toml {#lst:config title="Listado 3.1 · ostler.toml"}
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

1. La dirección del servidor y de su página de estado. Déjala en la interfaz local y pon un proxy delante.
2. Cuatro procesos toman trabajos de esta cola a la vez. El correo tarda en salir y cuesta poco.
3. El primer reintento espera dos segundos, y cada espera dobla la anterior.
4. Ninguna espera pasa de diez minutos, haga los intentos que haga el trabajo.
5. Un solo worker: dos informes nunca escriben a la vez el mismo archivo.

:::paragraphs{style="resume"}
Un trabajo que falla `retry_limit` veces no se borra: pasa al estado `dead` y espera allí a que alguien lo reintente. Las esperas de :conum[3]{of="lst:config"} y :conum[4]{of="lst:config"} suman unos cuarenta minutos antes de que eso ocurra.
:::

## Escribir una tarea

Una tarea es una función de Python con un decorador. El worker la llama con los argumentos guardados en el trabajo.

```python {#lst:task title="Listado 3.2 · shop/tasks.py"}
@task(queue="mail", retry=Retry(limit=5))  # <1>
def send_receipt(order_id: int) -> None:
    order = Order.load(order_id)           # <2>
    if order.receipt_sent:
        return                             # <3>
    mailer.send(order.email, render(order))
    order.mark_receipt_sent()              # <4>
```

1. El decorador nombra la cola y fija el límite de reintentos de esta tarea.
2. El trabajo guarda el número del pedido, así que cada intento lee el pedido tal como está.
3. Un reintento tras un envío que sí salió mandaría dos correos. La marca lo impide.
4. Se marca después de enviar: un segundo recibo es el error menor.

## Vigilar las colas

Cada trabajo es una fila de la tabla `ostler_jobs`, así que cualquier cliente SQL puede contarlos. El listado 3.3 cuenta los trabajos de la última hora por cola y estado.

```sql {title="Listado 3.3 · Trabajos de la última hora"}
SELECT queue, state, count(*) AS jobs           -- <.>
FROM ostler_jobs
WHERE enqueued_at > now() - interval '1 hour'   -- <.>
GROUP BY queue, state
ORDER BY queue, state;                          -- <.>
```

1. Una cola sin trabajos en la última hora no aparece.
2. `enqueued_at` tiene índice; la consulta solo lee las filas recientes.
3. Ordenar por estado pone `dead` antes que `done`, la fila que hay que leer primero.

La página de estado muestra las mismas cuentas. Su plantilla es HTML con marcadores entre llaves dobles, y cada instalación puede cambiarla.

```html {title="Listado 3.4 · templates/queue.html"}
<section class="queue">
  <h2>{{ queue.name }}</h2>
  <meter value="{{ queue.busy }}"
         max="{{ queue.workers }}"></meter>   <!--1-->
  <p>{{ queue.dead }} muertos en 1 h</p>      <!--2-->
  <a href="retry/{{ queue.name }}">Reintentar</a>  <!--3-->
</section>
```

1. El medidor se llena a medida que los workers toman trabajos; lleno, la cola va atrasada.
2. Aquí solo cuentan los trabajos muertos. Uno que aún se reintenta no es todavía un fallo.
3. El enlace reintenta todos los trabajos muertos de la cola. Antes pide confirmación.

## Escribir para este manual

El manual se escribe en AsciiDoc, y un *pull request* que cambia un listado debe actualizar también sus llamadas. Una llamada es un número al final de una línea, dentro del comentario del lenguaje; las líneas que siguen al bloque explican cada número. Este es el original del listado 3.2, recortado:

```asciidoc {title="Listado 3.5 · tasks.adoc"}
[source,python]
----
@task(queue="mail", retry=Retry(limit=5))  # \<1>
def send_receipt(order_id: int) -> None:
    order = Order.load(order_id)           # \<2>
----
<1> El decorador nombra la cola.
<2> La tarea lee el pedido de nuevo.
```

:::paragraphs{style="resume"}
Escribe `<.>` en lugar de un número mientras un listado siga cambiando: la compilación numera las marcas en orden, y la lista debe seguir el mismo orden. Nunca teclees un dígito en círculo dentro del código: quien copie el listado lo pegaría en un programa.
:::
