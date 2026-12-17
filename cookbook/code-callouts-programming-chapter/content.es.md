---
title: "Java moderno en la práctica"
subtitle: "Records, streams y el código que ya no hace falta escribir"
author: "Mara Lindqvist"
---

# Datos que dicen lo que son {chapter="4" topics="Records como portadores de datos · Constructores compactos · Streams que agrupan"}

La mayoría de las clases en una aplicación empresarial solo transportan datos. Un `Customer` guarda nombre y correo; un `Order`, una fecha, un cliente y sus líneas. Durante años cada una ocupaba cincuenta líneas: campos privados, constructor, getters, `equals`, `hashCode` y un `toString` que alguien olvidaba actualizar. Java 16 redujo esa clase a una sola línea. Este capítulo muestra qué genera el compilador, dónde conviene escribir código propio y cómo combinar records y streams sobre los pedidos de una semana.

## Un record en una línea

El listado 4.1 declara un punto en el plano. La cabecera :conum[1]{of="lst:point"} nombra los componentes y, a partir de ella, el compilador genera los campos, el constructor canónico, los accesores y los tres métodos de valor que necesita todo portador de datos.

```java {#lst:point callouts title="Listado 4.1 · Point.java"}
public record Point(int x, int y) { // <1>

    public Point { // <2>
        if (x < 0 || y < 0) {
            throw new IllegalArgumentException("x or y < 0");
        }
    }

    public double distanceTo(Point other) { // <3>
        int dx = x - other.x(), dy = y - other.y(); // <4>
        return Math.sqrt(dx * dx + dy * dy);
    }
}
```

1. La cabecera constituye toda la declaración de datos: dos campos `private final`, un constructor que recibe ambos, los accesores `x()` e `y()`, y los métodos `equals`, `hashCode` y `toString` calculados sobre los dos componentes.
2. Un constructor compacto omite la lista de parámetros. Se ejecuta antes de asignar los campos, así que permite validar o normalizar los argumentos sin repetir sus nombres.
3. Un record admite cualquier método que opere sobre sus componentes. No puede declarar campos de instancia adicionales: su estado es la cabecera y nada más.
4. Los accesores no llevan prefijo `get`. Dentro del record los campos también se leen directamente, como `x` e `y` aquí.

:::paragraphs{style="resume"}
Dos puntos con las mismas coordenadas son iguales y un `HashSet` conserva solo uno. Es el comportamiento propio de un tipo de valor y la razón para preferir un record a una clase siempre que los datos basten. Como la guarda de :conum[2] se ejecuta en cada construcción, en ningún punto del programa puede existir un `Point` con una coordenada negativa.
:::

## Records en un stream

Los records demuestran su valor cuando un programa procesa miles de instancias. El listado 4.2 agrupa los pedidos de una semana por cliente y suma el gasto de cada uno. Cada línea de la cadena nombra un paso concreto.

```java {#lst:totals callouts title="Listado 4.2 · Totals.java"}
record Order(String client, LocalDate date, BigDecimal total) {} // <1>

var totals = orders.stream()
    .filter(o -> !o.date().isBefore(monday)) // <2>
    .collect(groupingBy(Order::client, // <3>
        TreeMap::new,
        reducing(ZERO, Order::total, BigDecimal::add))); // <4>

totals.forEach((name, sum) ->
    System.out.printf("%-12s %8.2f%n", name, sum)); // <5>
```

1. Un record local, declarado junto al código que lo usa. No necesita un archivo propio.
2. Conserva los pedidos a partir del lunes. El accesor `date()` se lee como el campo que representa.
3. La clave de agrupación, pasada como referencia de método (`groupingBy` y `reducing` provienen de `Collectors`, importados de forma estática).
4. `TreeMap::new` ordena los clientes alfabéticamente; `reducing` suma los importes de cada grupo partiendo de cero.
5. Imprime una línea por cliente: el nombre alineado a la izquierda en doce columnas y el total a la derecha en ocho.

:::paragraphs{style="resume"}
Leída desde :conum[2]{of="lst:totals"} hacia abajo, la cadena formula la pregunta en el orden en que la haríamos: los pedidos de esta semana, agrupados por cliente y sumados. Ningún paso modifica estado compartido, así que cambiar a `parallelStream()` no exige otro ajuste.
:::

## Dónde se acaban los records

Un record es implícitamente `final`, no puede extender otra clase ni contener campos mutables propios. Una entidad que cambia a lo largo de su ciclo de vida —como un pedido que pasa de *realizado* a *enviado*— sigue perteneciendo a una clase ordinaria. El record es la instantánea: el `Order` del listado 4.2 es lo que lee un informe financiero, no lo que actualiza el almacén.

Conviene recordar un matiz: la inmutabilidad de un record es superficial. El compilador marca como `final` cada referencia de componente, no el objeto al que apunta. Si un record incluye un `List<LineItem>` en lugar de escalares, quien conserve una referencia a la lista original todavía podrá alterarla tras la construcción salvo que el constructor compacto cierre la frontera con `items = List.copyOf(items)`. Esa copia defensiva cuesta una línea y garantiza que la instantánea permanezca intacta mientras viva en la JVM.

El capítulo 5 enfrenta ambos tipos en la capa de persistencia y muestra cómo proyectar entidades JPA mutables en records de solo lectura para consultas e informes. Cuando los records modelan esas proyecciones, los patrones de record de Java 21 permiten desestructurar sus componentes directamente en un `switch` sin invocar un solo accesor, logrando ramificaciones concisas y verificadas por el compilador.
