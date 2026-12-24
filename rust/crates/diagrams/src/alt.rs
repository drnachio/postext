//! Alternative text made from the model of a diagram: what it is and what it
//! holds, and as a longer description how its parts connect. Connections are
//! arrows, which read in any language.
use crate::{
    locale::short_date,
    model::{CommitForm, Event, Line, Model, Shape, Topic},
    text::{is_space, plain, round},
};
use std::collections::HashMap;

struct Words {
    /// Names in the order of `Kind`.
    kinds: [&'static str; 13],
    /// What stands before and after the number of names left out.
    more: [&'static str; 2],
    largest: &'static str,
}

#[rustfmt::skip]
const EN: Words = Words {
    kinds: ["Flowchart", "Sequence diagram", "State diagram", "Class diagram", "Entity-relationship diagram", "Pie chart", "Chart", "Quadrant chart", "Gantt chart", "Timeline", "Mind map", "Git graph", "User journey"],
    more: ["and ", " more"],
    largest: "largest",
};
#[rustfmt::skip]
const ES: Words = Words {
    kinds: ["Diagrama de flujo", "Diagrama de secuencia", "Diagrama de estados", "Diagrama de clases", "Diagrama entidad-relación", "Gráfico circular", "Gráfico", "Gráfico de cuadrantes", "Diagrama de Gantt", "Cronología", "Mapa mental", "Grafo de Git", "Recorrido de usuario"],
    more: ["y ", " más"],
    largest: "mayor",
};
#[rustfmt::skip]
const CA: Words = Words {
    kinds: ["Diagrama de flux", "Diagrama de seqüència", "Diagrama d'estats", "Diagrama de classes", "Diagrama entitat-relació", "Gràfic circular", "Gràfic", "Gràfic de quadrants", "Diagrama de Gantt", "Cronologia", "Mapa mental", "Graf de Git", "Recorregut d'usuari"],
    more: ["i ", " més"],
    largest: "més gran",
};
#[rustfmt::skip]
const FR: Words = Words {
    kinds: ["Logigramme", "Diagramme de séquence", "Diagramme d'états", "Diagramme de classes", "Diagramme entité-association", "Graphique circulaire", "Graphique", "Graphique en quadrants", "Diagramme de Gantt", "Frise chronologique", "Carte mentale", "Graphe Git", "Parcours utilisateur"],
    more: ["et ", " de plus"],
    largest: "le plus grand",
};
#[rustfmt::skip]
const DE: Words = Words {
    kinds: ["Flussdiagramm", "Sequenzdiagramm", "Zustandsdiagramm", "Klassendiagramm", "Entity-Relationship-Diagramm", "Kreisdiagramm", "Diagramm", "Quadrantendiagramm", "Gantt-Diagramm", "Zeitleiste", "Mindmap", "Git-Graph", "User Journey"],
    more: ["und ", " weitere"],
    largest: "größter Anteil",
};
#[rustfmt::skip]
const IT: Words = Words {
    kinds: ["Diagramma di flusso", "Diagramma di sequenza", "Diagramma degli stati", "Diagramma delle classi", "Diagramma entità-relazione", "Grafico a torta", "Grafico", "Grafico a quadranti", "Diagramma di Gantt", "Linea del tempo", "Mappa mentale", "Grafo Git", "Percorso utente"],
    more: ["e altri ", ""],
    largest: "maggiore",
};
#[rustfmt::skip]
const PT: Words = Words {
    kinds: ["Fluxograma", "Diagrama de sequência", "Diagrama de estados", "Diagrama de classes", "Diagrama entidade-relacionamento", "Gráfico de pizza", "Gráfico", "Gráfico de quadrantes", "Gráfico de Gantt", "Linha do tempo", "Mapa mental", "Grafo do Git", "Jornada do usuário"],
    more: ["e mais ", ""],
    largest: "maior",
};

impl Words {
    fn of(language: &str) -> &'static Self {
        match language.to_lowercase().split(['-', '_']).next().unwrap_or_default() {
            "es" => &ES,
            "ca" => &CA,
            "fr" => &FR,
            "de" => &DE,
            "it" => &IT,
            "pt" => &PT,
            _ => &EN,
        }
    }

    /// The first `most` names and how many are left.
    fn list(&self, names: &[String], most: usize) -> String {
        let names: Vec<&str> = names.iter().map(String::as_str).filter(|n| !n.is_empty()).collect();
        let mut out = names[..names.len().min(most)].join(", ");
        if names.len() > most {
            let [before, after] = self.more;
            out += &format!(", {before}{}{after}", names.len() - most);
        }
        out
    }
}

/// Words on one line with single spaces.
fn clean(s: &str) -> String {
    s.split(is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

fn joined<T>(items: &[T], one: impl Fn(&T) -> String) -> String {
    items.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// The alternative text and the longer description.
pub(crate) fn describe(model: &Model, language: &str, title: Option<&str>) -> (String, String) {
    let words = Words::of(language);
    let mut head = words.kinds[model.kind() as usize].to_owned();
    if let Some(title) = title.filter(|t| !t.is_empty()) {
        head += &format!(": {}", clean(title));
    }
    let counted = |names: &[String]| format!("{head} ({}): {}.", names.len(), words.list(names, 8));
    match model {
        Model::Graph(m) => {
            let mut labels = HashMap::new();
            for n in &m.nodes {
                labels.entry(n.id.as_str()).or_insert(n.label.as_str());
            }
            let label = |id: &str, otherwise: &str| {
                let words = clean(labels.get(id).copied().filter(|l| !l.is_empty()).unwrap_or(id));
                if words.is_empty() { otherwise.to_owned() } else { words }
            };
            let dot = |s: Shape| matches!(s, Shape::Start | Shape::End | Shape::Bar);
            let named = m.nodes.iter().filter(|n| !dot(n.shape) && !n.label.is_empty());
            let names: Vec<_> = named.map(|n| clean(&n.label)).collect();
            let edges: Vec<_> = m.edges.iter().filter(|e| e.line != Line::Invisible).collect();
            let links = joined(&edges, |e| {
                let words = e.label.as_deref().filter(|l| !l.is_empty());
                let words = words.map(|l| format!(" ({})", clean(l))).unwrap_or_default();
                format!("{} → {}{words}", label(&e.from, "●"), label(&e.to, "◉"))
            });
            (counted(&names), links)
        }
        Model::Sequence(m) => {
            let mut labels = HashMap::new();
            for p in &m.participants {
                labels.entry(p.id.as_str()).or_insert(p.label.as_str());
            }
            let name = |id: &str| clean(labels.get(id).copied().unwrap_or(id));
            let messages = m.events.iter().filter_map(|e| match e {
                Event::Message { from, to, text, .. } => {
                    let words = if text.is_empty() { String::new() } else { format!(": {}", clean(text)) };
                    Some(format!("{} → {}{words}", name(from), name(to)))
                }
                _ => None,
            });
            let names: Vec<_> = m.participants.iter().map(|p| clean(&p.label)).collect();
            (counted(&names), messages.collect::<Vec<_>>().join("; "))
        }
        Model::Pie(m) => {
            let sum = m.slices.iter().fold(0., |sum, s| sum + s.value.max(0.));
            let total = if sum == 0. { 1. } else { sum };
            let share = |v: f64| format!("{} %", plain(round(v / total * 1000.) / 10.));
            let top = m.slices.iter().reduce(|top, s| if s.value > top.value { s } else { top });
            let top = top.map(|s| format!(", {}: {} {}", words.largest, clean(&s.label), share(s.value)));
            let alt = format!("{head} ({}){}.", m.slices.len(), top.unwrap_or_default());
            (alt, joined(&m.slices, |s| format!("{} {}", clean(&s.label), share(s.value))))
        }
        Model::XyChart(m) => {
            let categories = m.categories.as_deref().unwrap_or_default();
            let series = joined(&m.series, |s| {
                let name = s.label.as_deref().filter(|l| !l.is_empty());
                let name = name.map(|l| format!("{}: ", clean(l))).unwrap_or_default();
                let values = s.values.iter().enumerate().map(|(i, v)| match categories.get(i) {
                    Some(category) => format!("{category} {}", plain(*v)),
                    None => format!("{} {}", i + 1, plain(*v)),
                });
                name + &values.collect::<Vec<_>>().join(", ")
            });
            let axis = m.y_title.as_deref().filter(|t| !t.is_empty());
            let axis = axis.map(|t| format!(", {}", clean(t))).unwrap_or_default();
            let held = if categories.is_empty() { "".into() } else { format!(" ({})", words.list(categories, 6)) };
            (format!("{head}{axis}{held}."), series)
        }
        Model::Quadrant(m) => {
            let names: Vec<_> = m.points.iter().map(|p| clean(&p.label)).collect();
            let points = joined(&m.points, |p| format!("{} ({}, {})", clean(&p.label), plain(p.x), plain(p.y)));
            (counted(&names), points)
        }
        Model::Gantt(m) => {
            let day = |t: f64| short_date(t, language, m.has_time);
            let names: Vec<_> = m.tasks.iter().map(|t| clean(&t.label)).collect();
            let tasks = joined(&m.tasks, |t| {
                let end = if t.milestone { String::new() } else { format!(" → {}", day(t.end)) };
                format!("{}: {}{end}", clean(&t.label), day(t.start))
            });
            (counted(&names), tasks)
        }
        Model::Timeline(m) => {
            let names: Vec<_> = m.periods.iter().map(|p| clean(&p.label)).collect();
            let periods = joined(&m.periods, |p| {
                let events = p.events.iter().map(|e| clean(e)).collect::<Vec<_>>().join(", ");
                format!("{}{}{events}", clean(&p.label), if p.events.is_empty() { "" } else { ": " })
            });
            (counted(&names), periods)
        }
        Model::Mindmap(m) => {
            let branches: &[Topic] = m.root.as_ref().map_or(&[], |r| &r.children);
            let names = |topics: &[Topic]| topics.iter().map(|t| clean(&t.label)).collect::<Vec<_>>();
            if let Some(root) = &m.root {
                head += &format!(": {}", clean(&root.label));
            }
            let held = words.list(&names(branches), 8);
            let description = joined(branches, |b| {
                let arrow = if b.children.is_empty() { "" } else { " → " };
                format!("{}{arrow}{}", clean(&b.label), names(&b.children).join(", "))
            });
            (format!("{head} ({}): {held}.", branches.len()), description)
        }
        Model::GitGraph(m) => {
            let names: Vec<_> = m.branches.iter().map(|b| b.name.clone()).collect();
            let merges: Vec<_> = m.commits.iter().filter(|c| c.form == CommitForm::Merge).collect();
            let merges = joined(&merges, |c| {
                let from = c.parents.get(1).and_then(|id| m.commits.iter().find(|x| x.id == *id));
                format!("{} → {}", from.map_or("?", |f| &f.branch), c.branch)
            });
            (counted(&names), merges)
        }
        Model::Journey(m) => {
            let names: Vec<_> = m.tasks.iter().map(|t| clean(&t.label)).collect();
            let tasks = joined(&m.tasks, |t| {
                let actors = if t.actors.is_empty() { String::new() } else { format!(" ({})", t.actors.join(", ")) };
                format!("{} {}/5{actors}", clean(&t.label), plain(t.score))
            });
            (counted(&names), tasks)
        }
    }
}
