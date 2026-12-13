---
title: "Modern Java at Work"
subtitle: "Records, streams and the code that no longer needs writing"
author: "Mara Lindqvist"
---

# Data that says what it is {chapter="4" topics="Records as plain data carriers · Compact constructors · Streams that group and count"}

Most classes in a business application carry data and do little else. A `Customer` holds a name and an email address, an `Order` a date, a customer and some lines. For years each of them took fifty lines: private fields, a constructor, getters, `equals`, `hashCode` and a `toString` that someone forgot to update. Java 16 made that class one line long. This chapter shows what the compiler writes for you, where you still need to write code, and how records combine with streams to answer questions about a list of orders.

## A record in one line

Listing 4.1 declares a point on a plane. The header :conum[1] names the components, and from it the compiler writes the fields, the constructor, the accessors and the three methods every value class needs.

```java {#lst:point callouts title="Listing 4.1 · Point.java"}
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

1. The header is the whole declaration of the data: two `private final` fields, a constructor that takes both, the accessors `x()` and `y()`, and `equals`, `hashCode` and `toString` that read both components.
2. A compact constructor has no parameter list. It runs before the fields are assigned, so it can check or normalise the arguments without repeating them.
3. A record can hold any method that reads its components. It cannot add instance fields: its state is the header and nothing else.
4. The accessors have no `get` prefix. Inside the record the fields can also be read directly, as `x` is here.

:::paragraphs{style="resume"}
Two points with the same coordinates are equal, and a `HashSet` keeps only one of them. That is the behaviour a value needs, and the reason to prefer a record over a class whenever the data is all there is. The check in :conum[2] runs on every construction, so no `Point` with a negative coordinate can exist anywhere in the program.
:::

## Records in a stream

Records pay off when a program holds many of them. Listing 4.2 groups a week's orders by customer and adds up what each one spent. Every line of the pipeline names one step.

```java {#lst:totals callouts title="Listing 4.2 · Totals.java"}
record Order(String customer, LocalDate date, BigDecimal amount) {} // <1>

var totals = orders.stream()
    .filter(o -> !o.date().isBefore(monday)) // <2>
    .collect(groupingBy(Order::customer, // <3>
        TreeMap::new,
        reducing(ZERO, Order::amount, BigDecimal::add))); // <4>

totals.forEach((name, sum) ->
    System.out.printf("%-12s %8.2f%n", name, sum)); // <5>
```

1. A local record declared next to the code that uses it. It needs no file of its own.
2. Keeps the orders from Monday on. The accessor `date()` reads like the field it is.
3. The key of each group, a method reference to the accessor (`groupingBy` and `reducing` come from `Collectors`, imported statically).
4. `TreeMap::new` sorts the customers by name; `reducing` adds the amounts of each group, starting from zero.
5. Prints one line per customer, the name left-aligned in twelve columns and the sum right-aligned in eight.

:::paragraphs{style="resume"}
Read the pipeline from :conum[2]{of="lst:totals"} down and it states the question in the order you would ask it: the orders of this week, by customer, summed. Nothing in it changes a variable, so it can run on a parallel stream with no other change.
:::

## Where records stop

A record is final, cannot extend another class and cannot hold mutable state of its own. An entity that changes over its life, such as an order that moves from *placed* to *shipped*, is still a class. The record is the snapshot: the `Order` of Listing 4.2 is what a report reads, not what the warehouse updates. Chapter 5 shows how the two meet at the edge of the persistence layer.
