---
title: "Manual del mostrador de préstamo"
author: "Biblioteca municipal, sucursal de Valdenorte"
---

# El mostrador de préstamo {kicker="Primera parte · Procedimientos"}

Este manual es para los voluntarios que atienden el mostrador de préstamo de una pequeña biblioteca de barrio las tardes de diario y los sábados por la mañana. Recoge las tres tareas que se repiten a cada hora en el mostrador: prestar un libro, resolver una duda de renovación y recibir una devolución. Cada procedimiento está dibujado como un diagrama, porque con cola en el mostrador un diagrama se sigue antes que un párrafo, y cada uno se guarda en el mismo archivo que el texto, de modo que, cuando cambia un procedimiento, el dibujo cambia con él.

Las cajas con fondo verde claro marcan los pasos que haces tú. Las cajas con borde teja señalan los momentos en que te detienes y avisas al bibliotecario de guardia. Todo lo demás es una pregunta que respondes mirando la pantalla.

## Prestar un libro

Casi todos los préstamos llevan menos de un minuto. El socio entrega el carné y una pila de libros; pasas el carné por el escáner y luego cada ejemplar, y el sistema responde a cada lectura con una fecha de devolución o con el motivo por el que no puede prestarlo. La :ref{id="fig:lend"} muestra las comprobaciones en el orden en que las hace el sistema.

```mermaid {caption="Préstamo de un libro en el mostrador" #fig:lend placement=here}
flowchart TD
  A([Lector en el mostrador]) --> B[Pasar el carné]:::action
  B --> C{¿Carné en vigor?}
  C -->|no| D[Renovar el carné]:::action
  D --> C
  C -->|sí| E{¿Debe más de 5 €?}
  E -->|sí| F[Llamar al bibliotecario]:::staff
  E -->|no| G[Pasar cada libro]:::action
  F -.->|resuelto| G
  G --> H{¿Tiene reserva?}
  H -->|sí| I[Dejarlo en reservas]:::action
  H -->|no| J[Sellar la fecha de devolución]:::action
  J --> K([Libros entregados])
```

Un carné caducado se renueva en el mostrador comprobando la dirección del lector con un documento de identidad; el número de carné no cambia. Las multas nunca se resuelven en el mostrador: el bibliotecario decide si se perdonan, y la línea de puntos del dibujo es el único camino para pasar de esa caja.

## Renovar desde casa

Los lectores renuevan casi todos sus préstamos desde casa. Solo verás una renovación en el mostrador cuando la web la rechace y el lector venga a preguntar por qué. La :ref{id="fig:renew"} muestra los pasos que comprueba la web, para que puedas explicarle qué comprobación detuvo el trámite.

```mermaid {caption="Lo que ocurre cuando un lector renueva desde casa" #fig:renew placement=here}
sequenceDiagram
  autonumber
  actor Lector
  participant Web as Web de la biblioteca
  participant Catálogo
  Lector->>Web: Renovar todos los préstamos
  Web->>Catálogo: Comprobar cada préstamo
  alt reservado para otro lector
    Catálogo-->>Web: rechazado, reservado
  else ya renovado dos veces
    Catálogo-->>Web: rechazado, límite alcanzado
  else
    Catálogo-->>Web: nueva fecha de devolución
  end
  Web-->>Lector: Resumen por correo
  Note over Lector,Web: Si se rechaza, mantiene su fecha
```

Un préstamo se puede renovar dos veces. Tras la segunda renovación el libro tiene que volver al mostrador, aunque nadie lo espere, para revisar su estado y el código de barras.

## La vida de un ejemplar

Cada ejemplar del catálogo figura en uno de seis estados, y la pantalla lo muestra junto al código de barras. Cuando un lector pregunta por un libro, ese estado te indica dónde buscarlo.

```mermaid {caption="Los estados de un ejemplar y lo que lo hace pasar de uno a otro" #fig:states placement=here}
stateDiagram-v2
  state "En estante" as EnEstante
  state "Reparación" as Reparacion
  [*] --> EnEstante
  EnEstante --> Reservado: reservado
  EnEstante --> Prestado: prestado
  Reservado --> Prestado: recogido
  Prestado --> Vencido: pasó la fecha
  Prestado --> Devuelto: devuelto
  Vencido --> Devuelto: devuelto
  Devuelto --> EnEstante: revisado
  Devuelto --> Reparacion: dañado
  Reparacion --> EnEstante: arreglado
  Reparacion --> [*]: dado de baja
  class Reservado,Devuelto action
  class Reparacion staff
```

Todo ejemplar que vuelve queda como Devuelto hasta que alguien lo revisa. Si está en buen estado, pasa al carro de colocación; si presenta algún daño, va a la bandeja de reparaciones con el desperfecto anotado en una papeleta dentro de la cubierta.

# El año en el mostrador {kicker="Segunda parte · Cifras"}

Las cifras de esta parte salen de los préstamos del año pasado en esta sucursal. Están aquí para que los voluntarios nuevos sepan cuándo hay más trabajo en el mostrador y qué suelen pedir los lectores.

## Adónde van los préstamos

Los libros infantiles concentran la mayor parte de lo que sale del edificio, como muestra la :ref{id="fig:share"}; la ficción para adultos va detrás. La no ficción representa una parte pequeña de los préstamos pero la mayoría de las consultas en el mostrador, porque quien busca un tema rara vez conoce el título exacto.

```mermaid {caption="Préstamos por sección, el año pasado" #fig:share placement=here}
pie
  "Infantil" : 41
  "Ficción adultos" : 32
  "No ficción" : 19
  "Audiolibros" : 8
```

## Cuándo hay más trabajo

Los préstamos suben durante el otoño y llegan al máximo en diciembre, cuando cierran los colegios y las familias vienen juntas. La :ref{id="fig:month"} recoge los préstamos mensuales del año pasado en barras, con el año anterior como línea.

```mermaid {caption="Préstamos por mes, el año pasado (barras) y el anterior (línea)" #fig:month size=page placement=here}
xychart-beta
  x-axis [ene, feb, mar, abr, may, jun, jul, ago, sep, oct, nov, dic]
  y-axis "Préstamos" 0 --> 1600
  bar [980, 940, 1010, 1080, 1020, 900, 1240, 1310, 1050, 1180, 1290, 1520]
  line [910, 900, 960, 990, 1000, 880, 1050, 1120, 1010, 1100, 1210, 1430]
```

Julio y agosto tienen mucho trabajo por otra razón: el club de lectura de verano, iniciado hace dos años, acerca a niños que nunca han tenido carné, y la distancia entre las barras y la línea es mayor en esos dos meses. Conviene prever un voluntario adicional los sábados por la mañana durante ambos meses.

:::paragraphs{style="colophon"}
Compuesto en Source Serif 4 y Source Sans 3 (SIL Open Font License) · Diagramas escritos en Mermaid en el propio texto y dibujados por Postext · Texto: original, CC BY 4.0.
:::
