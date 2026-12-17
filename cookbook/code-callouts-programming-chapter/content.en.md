---
title: "Modern Java at Work"
subtitle: "Records, streams, and the code that no longer needs writing"
author: "Mara Lindqvist"
---

# Data that says what it is {chapter="4" topics="Records as plain data carriers · Compact constructors · Streams that group and sum"}

Most classes in a business application carry data and do little else. A `Customer` holds a name and an email address; an `Order` holds a date, a customer, and line items. For years each of them took fifty lines: private fields, a constructor, getters, `equals`, `hashCode`, and a `toString` that someone forgot to update. Java 16 reduced that class to a single line. This chapter shows what the compiler writes for you, where you still need to add code of your own, and how records combine with streams to answer questions about a week of orders.

## A record in one line

Listing 4.1 declares a point on a plane. The header :conum[1]{of="lst:point"} names the components, and from it the compiler generates the fields, the canonical constructor, the accessors, and the three value methods every data carrier needs.

```java {#lst:point callouts title="Listing 4.1 · Point.java"}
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

1. The header is the entire data declaration: two `private final` fields, a constructor that accepts both, the accessors `x()` and `y()`, and `equals`, `hashCode`, and `toString` built from both components.
2. A compact constructor omits the parameter list. It runs before the fields are assigned, so it can validate or normalize arguments without repeating their names.
3. A record can hold any method that computes from its components. It cannot declare extra instance fields: its state is the header and nothing else.
4. Accessors have no `get` prefix. Inside the record, fields can also be read directly, as `x` and `y` are here.

:::paragraphs{style="resume"}
Two points with the same coordinates are equal, and a `HashSet` keeps only one of them. That is the behavior a value type needs, and the reason to prefer a record over a class whenever the data is all there is. Because the guard in :conum[2] runs on every construction, no `Point` with a negative coordinate can exist anywhere in the program.
:::

## Records in a stream

Records pay off most when a program processes thousands of them. Listing 4.2 groups a week's orders by client and sums what each one spent. Every line of the pipeline names a single step.

```java {#lst:totals callouts title="Listing 4.2 · Totals.java"}
record Order(String client, LocalDate date, BigDecimal total) {} // <1>

var totals = orders.stream()
    .filter(o -> !o.date().isBefore(monday)) // <2>
    .collect(groupingBy(Order::client, // <3>
        TreeMap::new,
        reducing(ZERO, Order::total, BigDecimal::add))); // <4>

totals.forEach((name, sum) ->
    System.out.printf("%-12s %8.2f%n", name, sum)); // <5>
```

1. A local record declared beside the code that uses it. It needs no source file of its own.
2. Keeps orders from Monday onward. The accessor `date()` reads like the field it represents.
3. The grouping key, passed as a method reference (`groupingBy` and `reducing` come from `Collectors`, imported statically).
4. `TreeMap::new` sorts clients alphabetically; `reducing` adds the totals in each group, starting from zero.
5. Prints one line per client, the name left-aligned in twelve columns and the total right-aligned in eight.

:::paragraphs{style="resume"}
Read the pipeline from :conum[2]{of="lst:totals"} downward and it states the question in the order you would ask it: this week's orders, grouped by client, summed. Nothing in the pipeline mutates shared state, so switching to `parallelStream()` takes no other change.
:::

## Where records stop

A record is implicitly `final`, cannot extend another class, and cannot hold mutable fields of its own. An entity that changes over its lifetime—such as an order moving from *placed* to *shipped*—still belongs in a regular class. The record is the snapshot: the `Order` in Listing 4.2 is what a financial report reads, not what the warehouse updates.

Keep one subtlety in mind: record immutability is shallow. The compiler makes every component reference `final`, not the object behind it. If a record carries a `List<LineItem>` instead of scalars, a caller that keeps a reference to the original list can still mutate it after construction unless the compact constructor seals the boundary with `items = List.copyOf(items)`. A defensive copy costs one line in the compact constructor and guarantees that the snapshot stays honest for as long as the JVM holds it.

Chapter 5 puts these two kinds of types side by side at the persistence boundary, mapping mutable JPA entities cleanly into read-only record projections for queries and reports. Once records represent those projections, Java 21 record patterns let a `switch` expression unpack their components directly without calling a single accessor—turning data-heavy branches into concise, compiler-checked code.
