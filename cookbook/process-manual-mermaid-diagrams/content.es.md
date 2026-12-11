---
title: "Manual del mostrador de préstamo"
author: "Biblioteca municipal, sucursal de Valdenorte"
---

# El mostrador de préstamo {kicker="Primera parte · Procedimientos"}

Este manual es para los voluntarios que atienden el mostrador de préstamo de una pequeña biblioteca de barrio las tardes de diario y los sábados por la mañana. Recoge las tres cosas que ocurren en el mostrador a cada hora: un lector se lleva un libro, un lector lo renueva y un ejemplar vuelve. Cada procedimiento está dibujado como un diagrama, porque con cola en el mostrador un diagrama se sigue antes que un párrafo, y cada diagrama está escrito en el mismo archivo que el texto, de modo que, cuando cambia un procedimiento, el dibujo cambia con él.

Las cajas en verde claro son lo que haces tú. Las cajas con borde teja son los puntos en los que te detienes y llamas al bibliotecario de guardia. Todo lo demás es una pregunta que respondes mirando la pantalla.

## Prestar un libro

Casi todos los préstamos llevan menos de un minuto. El lector entrega el carné y una pila de libros; pasas el carné por el lector y luego cada libro, y el sistema responde a cada lectura con una fecha de devolución o con el motivo por el que no puede prestarlo. La :ref{id="fig:lend"} muestra las preguntas en el orden en que las hace el sistema.

```mermaid {caption="Préstamo de un libro en el mostrador" #fig:lend}
flowchart TD
  A([Lector en el mostrador]) --> B[Pasar el carné]:::action
  B --> C{¿Carné en vigor?}
  C -->|no| D[Renovar el carné]:::action
  D --> C
  C -->|sí| E{¿Multas de más de cinco euros?}
  E -->|sí| F[Llamar al bibliotecario]:::staff
  E -->|no| G[Pasar cada libro]:::action
  F -.->|resuelto| G
  G --> H{¿Reservado para otro lector?}
  H -->|sí| I[Apartarlo en el estante de reservas]:::action
  H -->|no| J[Sellar la fecha de devolución]:::action
  J --> K([Libros entregados])
```

Un carné caducado se renueva en el mostrador comprobando la dirección del lector con un documento de identidad; el número de carné no cambia. Las multas nunca se resuelven en el mostrador: el bibliotecario decide si se perdonan, y la línea de puntos del dibujo es el único camino para pasar de esa caja.

## Renovar desde casa

Los lectores renuevan casi todos sus préstamos desde casa. Solo verás una renovación en el mostrador cuando la web la rechace y el lector venga a preguntar por qué. La :ref{id="fig:renew"} muestra lo que hace la web, para que puedas decirle al lector qué paso dijo que no.

```mermaid {caption="Lo que ocurre cuando un lector renueva desde casa" #fig:renew}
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
  Note over Lector,Web: Un préstamo rechazado conserva su fecha
```

Un préstamo se puede renovar dos veces. Después el libro tiene que volver al mostrador, aunque nadie lo espere, para que se revise su estado.

## La vida de un ejemplar

Cada ejemplar de las estanterías está en uno de unos pocos estados, y la pantalla muestra el estado junto al código de barras. Cuando un lector pregunta dónde está un libro, el estado te dice dónde buscarlo.

```mermaid {caption="Los estados de un ejemplar y lo que lo hace pasar de uno a otro" #fig:states}
stateDiagram-v2
  [*] --> EnEstante
  EnEstante --> Reservado: reservado
  EnEstante --> Prestado: prestado
  Reservado --> Prestado: recogido
  Prestado --> Vencido: pasó la fecha
  Prestado --> Devuelto: devuelto
  Vencido --> Devuelto: devuelto
  Devuelto --> EnEstante: revisado
  Devuelto --> Reparación: dañado
  Reparación --> EnEstante: arreglado
  Reparación --> [*]: dado de baja
```

Todo ejemplar que vuelve está Devuelto hasta que alguien lo revisa. Uno en buen estado va al carro para las estanterías; uno dañado va a la bandeja de reparaciones, con el defecto anotado en una tira de papel dentro del libro.

# El año en el mostrador {kicker="Segunda parte · Cifras"}

Las cifras de esta parte salen de los préstamos del año pasado en esta sucursal. Están aquí para que los voluntarios nuevos sepan cuándo hay más trabajo en el mostrador y a qué vienen los lectores.

## Adónde van los préstamos

Los libros infantiles son la mayor parte de lo que sale del edificio, como muestra la :ref{id="fig:share"}; la ficción para adultos va después. La no ficción es una parte pequeña de los préstamos pero la mayoría de las preguntas en el mostrador, porque quien busca un tema rara vez conoce el título.

```mermaid {caption="Préstamos por sección, el año pasado" #fig:share}
pie
  "Infantil" : 41
  "Ficción adultos" : 32
  "No ficción" : 19
  "Audiolibros" : 8
```

## Cuándo hay más trabajo

Los préstamos suben durante el otoño y llegan al máximo en diciembre, cuando cierran los colegios y las familias vienen juntas. La :ref{id="fig:month"} da los préstamos de cada mes en barras, con el año anterior como línea.

```mermaid {caption="Préstamos por mes, el año pasado (barras) y el anterior (línea)" #fig:month size=page}
xychart-beta
  x-axis [ene, feb, mar, abr, may, jun, jul, ago, sep, oct, nov, dic]
  y-axis "Préstamos" 0 --> 1600
  bar [980, 940, 1010, 1080, 1020, 900, 1240, 1310, 1050, 1180, 1290, 1520]
  line [910, 900, 960, 990, 1000, 880, 1050, 1120, 1010, 1100, 1210, 1430]
```

Julio y agosto tienen mucho trabajo por otra razón: el club de lectura de verano, que empezó hace dos años, trae a niños que nunca han tenido carné, y la distancia entre las barras y la línea es mayor en esos dos meses. Prevé un voluntario más los sábados por la mañana en los dos.

:::paragraphs{style="colophon"}
Compuesto en Source Serif 4 y Source Sans 3 (SIL Open Font License) · Los diagramas están escritos en Mermaid en el propio texto y los dibuja Postext · Texto: original, CC BY 4.0.
:::
