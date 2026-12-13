---
title: "Java moderno en la práctica"
subtitle: "Records, streams y el código que ya no hace falta escribir"
author: "Mara Lindqvist"
---

# Datos que dicen lo que son {chapter="4" topics="Records como simples portadores de datos · Constructores compactos · Streams que agrupan y suman"}

La mayoría de las clases de una aplicación de empresa llevan datos y hacen poco más. Un `Customer` guarda un nombre y un correo; un `Order`, una fecha, un cliente y unas líneas. Durante años cada una ocupó cincuenta líneas: campos privados, un constructor, getters, `equals`, `hashCode` y un `toString` que alguien olvidó actualizar. Java 16 dejó esa clase en una línea. Este capítulo muestra lo que el compilador escribe por usted, dónde sigue haciendo falta escribir código y cómo se combinan los records con los streams para responder preguntas sobre una lista de pedidos.

## Un record en una línea

El listado 4.1 declara un punto en el plano. La cabecera :conum[1] nombra los componentes, y a partir de ella el compilador escribe los campos, el constructor, los accesores y los tres métodos que necesita toda clase de valor.

```java {#lst:point callouts title="Listado 4.1 · Point.java"}
public record Point(int x, int y) { // <1>

    public Point { // <2>
        if (x < 0 || y < 0) {
            throw new IllegalArgumentException("negative coordinate");
        }
    }

    public double distanceTo(Point other) { // <3>
        int dx = x - other.x(), dy = y - other.y(); // <4>
        return Math.sqrt(dx * dx + dy * dy);
    }
}
```

1. La cabecera es toda la declaración de los datos: dos campos `private final`, un constructor que recibe ambos, los accesores `x()` e `y()`, y `equals`, `hashCode` y `toString`, que leen los dos componentes.
2. Un constructor compacto no tiene lista de parámetros. Se ejecuta antes de asignar los campos, así que puede comprobar o normalizar los argumentos sin repetirlos.
3. Un record puede tener cualquier método que lea sus componentes. No puede añadir campos de instancia: su estado es la cabecera y nada más.
4. Los accesores no llevan el prefijo `get`. Dentro del record los campos también se leen directamente, como `x` aquí.

:::paragraphs{style="resume"}
Dos puntos con las mismas coordenadas son iguales, y un `HashSet` guarda solo uno. Es el comportamiento que necesita un valor, y la razón para preferir un record a una clase siempre que los datos sean todo lo que hay. La comprobación de :conum[2] se ejecuta en cada construcción, así que en ningún punto del programa puede existir un `Point` con una coordenada negativa.
:::

## Records en un stream

Los records rinden cuando un programa maneja muchos. El listado 4.2 agrupa los pedidos de una semana por cliente y suma lo que gastó cada uno. Cada línea de la cadena nombra un paso.

```java {#lst:totals callouts title="Listado 4.2 · Totals.java"}
record Order(String customer, LocalDate date, BigDecimal amount) {} // <1>

var totals = orders.stream()
    .filter(o -> !o.date().isBefore(monday)) // <2>
    .collect(groupingBy(Order::customer, // <3>
        TreeMap::new,
        reducing(ZERO, Order::amount, BigDecimal::add))); // <4>

totals.forEach((name, sum) ->
    System.out.printf("%-12s %8.2f%n", name, sum)); // <5>
```

1. Un record local, declarado junto al código que lo usa. No necesita un fichero propio.
2. Se queda con los pedidos desde el lunes. El accesor `date()` se lee como el campo que es.
3. La clave de cada grupo, una referencia de método al accesor (`groupingBy` y `reducing` vienen de `Collectors`, importados de forma estática).
4. `TreeMap::new` ordena los clientes por nombre; `reducing` suma los importes de cada grupo, empezando por cero.
5. Imprime una línea por cliente, el nombre alineado a la izquierda en doce columnas y la suma a la derecha en ocho.

:::paragraphs{style="resume"}
Leída desde :conum[2]{of="lst:totals"} hacia abajo, la cadena plantea la pregunta en el orden en que uno la haría: los pedidos de esta semana, por cliente, sumados. Nada en ella cambia una variable, así que puede ejecutarse en un stream paralelo sin ningún otro cambio.
:::

## Dónde se acaban los records

Un record es final, no puede extender otra clase y no puede tener estado mutable propio. Una entidad que cambia a lo largo de su vida, como un pedido que pasa de *realizado* a *enviado*, sigue siendo una clase. El record es la instantánea: el `Order` del listado 4.2 es lo que lee un informe, no lo que actualiza el almacén. El capítulo 5 muestra cómo se encuentran los dos en el borde de la capa de persistencia.
