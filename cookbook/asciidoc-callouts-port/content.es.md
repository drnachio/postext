---
title: "Manual de Ostler"
subtitle: "Una cola de tareas pequeña en producción"
author: "Los colaboradores de Ostler"
---

# Workers, colas y los trabajos que las unen {kicker="CAPÍTULO 3" topics="El archivo de configuración · Escribir una tarea · Vigilar las colas · Escribir para este manual"}

Ostler guarda los trabajos pendientes en una base de datos y los reparte entre procesos *worker* hasta que cada uno termina con éxito o agota sus reintentos. Este capítulo recorre el archivo de configuración, construye una tarea que envía un recibo por correo y muestra dos formas de vigilar las colas en directo.

## El archivo de configuración

Ostler busca `ostler.toml` en el directorio de trabajo y, si no lo encuentra, recurre a `/etc/ostler`. El listado 3.1 configura una pequeña tienda que envía correo transaccional y genera un informe nocturno. Cada tabla bajo `[queues]` define una cola.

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

1. Dirección del servidor y de su página de estado. Déjala en la interfaz local detrás de un proxy inverso.
2. Cuatro *workers* toman trabajos a la vez; el correo es lento en red y ligero en CPU.
3. El primer reintento espera dos segundos y cada pausa duplica la anterior.
4. Ninguna espera supera diez minutos, por muchos intentos que queden.
5. Un solo *worker* evita que dos informes escriban a la vez en el mismo archivo.

:::paragraphs{style="resume"}
Un trabajo que falla `retry_limit` veces no se pierde: pasa al estado `dead` hasta que un operador lo relance. Las esperas de :conum[3]{of="lst:config"} y :conum[4]{of="lst:config"} reparten cinco reintentos en unos cuarenta minutos.
:::

## Escribir una tarea

Una tarea es una función de Python envuelta en un decorador. Al recoger un trabajo, el *worker* la invoca con los argumentos guardados.

```python {#lst:task title="Listado 3.2 · shop/tasks.py"}
@task(queue="mail", retry=Retry(limit=5))  # <1>
def send_receipt(order_id: int) -> None:
    order = Order.load(order_id)           # <2>
    if order.receipt_sent:
        return                             # <3>
    mailer.send(order.email, render(order))
    order.mark_receipt_sent()              # <4>
```

1. El decorador dirige la tarea a su cola y fija su límite de reintentos.
2. El trabajo guarda solo el número del pedido y lee siempre la fila actual.
3. Comprobar la marca impide que un reintento mande el correo dos veces.
4. Se marca tras enviar: un recibo duplicado es menor fallo que omitirlo.

## Vigilar las colas

Cada trabajo es una fila de `ostler_jobs`, así que cualquier cliente SQL puede inspeccionar las colas. El listado 3.3 resume la última hora por cola y estado.

```sql {title="Listado 3.3 · Trabajos de la última hora"}
SELECT queue, state, count(*) AS jobs           -- <.>
FROM ostler_jobs
WHERE enqueued_at > now() - interval '1 hour'   -- <.>
GROUP BY queue, state
ORDER BY queue, state;                          -- <.>
```

1. Las colas sin actividad en la última hora no aparecen en el resultado.
2. `enqueued_at` tiene índice, así que la consulta solo lee las filas recientes.
3. Ordenar por estado pone `dead` antes que `done` y muestra primero los fallos.

La página de estado integrada muestra las mismas cifras. Su plantilla HTML emplea marcadores entre llaves dobles y puede sustituirse en cada despliegue.

```html {title="Listado 3.4 · templates/queue.html"}
<section class="queue">
  <h2>{{ queue.name }}</h2>
  <meter value="{{ queue.busy }}"
         max="{{ queue.workers }}"></meter>   <!--1-->
  <p>{{ queue.dead }} muertos en 1 h</p>      <!--2-->
  <a href="retry/{{ queue.name }}">Reintentar</a>  <!--3-->
</section>
```

1. El medidor avanza con los *workers* ocupados; al tope señala saturación.
2. Aquí solo cuentan los trabajos muertos; uno que reintenta aún no ha fallado.
3. Reintenta todos los trabajos muertos de la cola tras pedir confirmación.

## Escribir para este manual

Este manual se escribe en AsciiDoc, así que todo *pull request* que cambie un listado debe mantener al día sus llamadas. Cada llamada pone una marca en el comentario final de la línea, y la lista siguiente explica cada número. El listado 3.5 muestra el original en AsciiDoc de :conum[1]{of="lst:task"} y :conum[2]{of="lst:task"} del listado 3.2:

```asciidoc {title="Listado 3.5 · tasks.adoc"}
[source,python]
----
@task(queue="mail", retry=Retry(limit=5))  # \<1>
def send_receipt(order_id: int) -> None:
    order = Order.load(order_id)           # \<2>
----
<1> El decorador dirige la tarea a su cola.
<2> Cada intento lee la fila actual del pedido.
```

:::paragraphs{style="resume"}
Usa `<.>` en lugar de dígitos fijos mientras un listado cambie: la compilación numera cada marca en orden, siempre que las notas sigan la misma secuencia. Nunca escribas un dígito en círculo dentro del código: quien copie el listado pegaría sintaxis inválida en su programa.
:::
