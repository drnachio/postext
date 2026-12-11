---
title: "Lending Desk Handbook"
author: "Northfield Branch Library"
---

# The Lending Desk {kicker="Part one · Procedures"}

This handbook is for the volunteers who keep the lending desk of a small branch library open on weekday evenings and Saturday mornings. It covers the three things that happen at the desk every hour: a reader borrows a book, a reader renews one, and a copy comes back. Each procedure is drawn as a diagram, because a diagram is quicker to follow with a queue at the desk than a paragraph is, and each diagram is written in the same file as the text, so that when a procedure changes the drawing changes with it.

The boxes in a light green are what you do yourself. The boxes outlined in rust are the points where you stop and call the librarian on duty. Everything else is a question you answer by looking at the screen.

## Lending a book

Most loans take less than a minute. The reader hands over a card and a pile of books; you scan the card, then each book, and the system answers each scan with a due date or a reason it cannot lend. :ref{id="fig:lend"} shows the questions in the order the system asks them.

```mermaid {caption="Lending a book at the desk" #fig:lend}
flowchart TD
  A([Reader at the desk]) --> B[Scan the card]:::action
  B --> C{Card valid?}
  C -->|no| D[Renew the card]:::action
  D --> C
  C -->|yes| E{Fines over five?}
  E -->|yes| F[Call the librarian]:::staff
  E -->|no| G[Scan each book]:::action
  F -.->|cleared| G
  G --> H{On hold for another reader?}
  H -->|yes| I[Set it aside on the holds shelf]:::action
  H -->|no| J[Stamp the due date]:::action
  J --> K([Books handed over])
```

A card that has expired is renewed at the desk with the reader's address checked against an identity document; the card number stays the same. Fines are never cleared at the desk: the librarian decides whether to waive them, and the dotted line in the drawing is the only way past that box.

## Renewing online

Readers renew most loans from home. You will only see a renewal at the desk when the website refuses one and the reader comes in to ask why. :ref{id="fig:renew"} shows what the website does, so you can tell the reader which step said no.

```mermaid {caption="What happens when a reader renews from home" #fig:renew}
sequenceDiagram
  autonumber
  actor Reader
  participant Site as Library website
  participant Catalogue
  Reader->>Site: Renew all loans
  Site->>Catalogue: Check each loan
  alt held for another reader
    Catalogue-->>Site: refused, on hold
  else renewed twice already
    Catalogue-->>Site: refused, limit reached
  else
    Catalogue-->>Site: new due date
  end
  Site-->>Reader: Summary by email
  Note over Reader,Site: A refused loan keeps its old due date
```

A loan can be renewed twice. After that the book must come back to the desk, even if no one is waiting for it, so that its condition can be checked.

## A copy's life

Every copy on the shelves is in one of a handful of states, and the screen shows the state next to the barcode. When a reader asks where a book is, the state tells you where to look.

```mermaid {caption="The states of a copy and what moves it between them" #fig:states}
stateDiagram-v2
  [*] --> OnShelf
  OnShelf --> OnHold: reserved
  OnShelf --> OnLoan: lent
  OnHold --> OnLoan: collected
  OnLoan --> Overdue: due date passed
  OnLoan --> Returned: returned
  Overdue --> Returned: returned
  Returned --> OnShelf: checked
  Returned --> Repair: damaged
  Repair --> OnShelf: mended
  Repair --> [*]: withdrawn
```

Every copy that comes back is Returned until someone has looked at it. A sound copy goes on the trolley for the shelves; a damaged one goes to the repair tray, with the fault written on a slip left in the book.

# The Year at the Desk {kicker="Part two · Figures"}

The figures in this part come from last year's loans at this branch. They are here so that new volunteers know when the desk is busiest and what readers come in for.

## Where the loans go

Children's books are the largest share of what leaves the building, as :ref{id="fig:share"} shows; adult fiction comes second. Non-fiction is a small share of loans but most of the questions at the desk, because a reader looking for a subject rarely knows the title.

```mermaid {caption="Loans by section, last year" #fig:share}
pie
  "Children's" : 41
  "Adult fiction" : 32
  "Non-fiction" : 19
  "Audiobooks" : 8
```

## When the desk is busy

Loans rise through the autumn and peak in December, when schools close and families come in together. :ref{id="fig:month"} gives the loans of each month as bars, with the year before as a line.

```mermaid {caption="Loans by month, last year (bars) and the year before (line)" #fig:month size=page}
xychart-beta
  x-axis [Jan, Feb, Mar, Apr, May, Jun, Jul, Aug, Sep, Oct, Nov, Dec]
  y-axis "Loans" 0 --> 1600
  bar [980, 940, 1010, 1080, 1020, 900, 1240, 1310, 1050, 1180, 1290, 1520]
  line [910, 900, 960, 990, 1000, 880, 1050, 1120, 1010, 1100, 1210, 1430]
```

July and August are busy for a different reason: the summer reading challenge, which began the year before last, brings in children who have never had a card, and the gap between the bars and the line is widest in those two months. Plan an extra volunteer for Saturday mornings in both months.

:::paragraphs{style="colophon"}
Set in Source Serif 4 and Source Sans 3 (SIL Open Font License) · The diagrams are written in Mermaid in the text and drawn by Postext · Text: original, CC BY 4.0.
:::
