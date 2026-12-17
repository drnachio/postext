---
title: "Lending Desk Handbook"
author: "Northfield Branch Library"
---

# The Lending Desk {kicker="Part one · Procedures"}

This handbook is for the volunteers who keep the lending desk of a small branch library open on weekday evenings and Saturday mornings. It covers the three routines that occupy the desk all shift: lending a book, handling an online renewal query, and checking in a return. Each procedure is drawn as a diagram, because a diagram is quicker to follow with a queue at the desk than a paragraph is, and each diagram lives in the same file as the prose, so when a procedure changes the drawing changes with it.

The pale green boxes mark the steps you carry out yourself. The boxes outlined in rust mark the points where you stop and call the librarian on duty. Everything else is a question you answer from the screen.

## Lending a book

Most loans take less than a minute. The reader hands over a card and a stack of books; you scan the card, then each book in turn, and the system answers each scan with a due date or a reason it cannot lend. :ref{id="fig:lend"} traces those checks in the order the system runs them.

```mermaid {caption="Lending a book at the desk" #fig:lend placement=here}
flowchart TD
  A([Reader at the desk]) --> B[Scan the card]:::action
  B --> C{Card valid?}
  C -->|no| D[Renew the card]:::action
  D --> C
  C -->|yes| E{Fines over £5?}
  E -->|yes| F[Call the librarian]:::staff
  E -->|no| G[Scan each book]:::action
  F -.->|cleared| G
  G --> H{On hold?}
  H -->|yes| I[Place on the holds shelf]:::action
  H -->|no| J[Stamp the due date]:::action
  J --> K([Books handed over])
```

An expired card can be renewed at the desk once you confirm the reader's address against photo ID; the card number stays the same. Fines are never cleared at the desk: the librarian decides whether to waive them, and the dotted line in the drawing is the only path past that box.

## Renewing online

Readers renew most loans from home. You will only deal with a renewal at the desk when the website refuses one and the reader comes in to ask why. :ref{id="fig:renew"} shows the checks the website runs, so you can tell the reader which step stopped it.

```mermaid {caption="What happens when a reader renews from home" #fig:renew placement=here}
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
  Note over Reader,Site: Old due dates stay unchanged
```

A loan can be renewed twice. After the second renewal the book must come back to the desk, even if no one is waiting for it, so its binding and barcode can be checked. Short-loan reference copies and inter-library loans cannot be renewed online at all; refer those requests to the librarian on duty.

## A copy's life

Every copy in the catalogue sits in one of six states, and the screen prints that state beside the barcode. When a reader asks where a book is, the state tells you where to look.

```mermaid {caption="The states of a copy and what moves it between them" #fig:states placement=here}
stateDiagram-v2
  state "On shelf" as OnShelf
  state "On hold" as OnHold
  state "On loan" as OnLoan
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
  class OnHold,Returned action
  class Repair staff
```

Every copy that comes back stays marked Returned until someone inspects it. A sound copy goes onto the shelving trolley; a damaged one goes into the repair tray with the fault noted on a slip tucked inside the front cover.

# The Year at the Desk {kicker="Part two · Figures"}

The figures in this part come from last year's loans at this branch. They are here so new volunteers know when the desk is busiest and what readers come in asking for.

## Where the loans go

Children's books make up the largest share of what leaves the building, as :ref{id="fig:share"} shows; adult fiction comes second. Non-fiction accounts for a smaller share of loans but most of the enquiries at the desk, because a reader looking for a subject rarely knows the exact title.

```mermaid {caption="Loans by section, last year" #fig:share placement=here}
pie
  "Children's" : 41
  "Adult fiction" : 32
  "Non-fiction" : 19
  "Audiobooks" : 8
```

## When the desk is busy

Loans rise steadily through the autumn and peak in December, when schools close and families visit together. :ref{id="fig:month"} shows last year's monthly loans as bars against the year before as a line.

```mermaid {caption="Loans by month, last year (bars) and the year before (line)" #fig:month size=page placement=here}
xychart-beta
  x-axis [Jan, Feb, Mar, Apr, May, Jun, Jul, Aug, Sep, Oct, Nov, Dec]
  y-axis "Loans" 0 --> 1600
  bar [980, 940, 1010, 1080, 1020, 900, 1240, 1310, 1050, 1180, 1290, 1520]
  line [910, 900, 960, 990, 1000, 880, 1050, 1120, 1010, 1100, 1210, 1430]
```

July and August are busy for a different reason: the summer reading challenge, launched two years ago, brings in children who have never held a library card, and the gap between the bars and the line is widest in those two months. Schedule an extra volunteer for Saturday mornings in both months.

:::paragraphs{style="colophon"}
Set in Source Serif 4 and Source Sans 3 (SIL Open Font License) · Diagrams written in Mermaid in the text and drawn by Postext · Text: original, CC BY 4.0.
:::
