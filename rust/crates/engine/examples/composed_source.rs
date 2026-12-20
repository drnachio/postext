//! Differential adapter. Only the test boundary serializes block indices.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{
    BlockKind, ParsedChapter, Parser, Source, SourceRange,
    composed::{Catalog, Fence, ModuleError, ModuleUse, NameError, PageSource, Piece, Scope, SlotProblem, SlotWarning},
};
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn fields(v: &mut Value) -> &mut serde_json::Map<String, Value> {
    v.as_object_mut().unwrap()
}
fn extend(v: &mut Value, other: Value) {
    fields(v).extend(other.as_object().unwrap().clone());
}
struct Projection(usize);
impl Projection {
    fn range(&self, r: SourceRange) -> Value {
        json!({"sourceStart":r.start.utf16-self.0,"sourceEnd":r.end.utf16-self.0})
    }
    fn fence(&self, f: &Fence) -> Value {
        let mut sources = json!({});
        for (k, v) in &f.sources {
            sources[k] = self.range(*v)
        }
        json!({"attrs":f.attrs,"template":f.template(),"attrSources":sources})
    }
    fn instance(&self, m: &ModuleUse) -> Value {
        let mut v = self.fence(&m.fence);
        extend(&mut v, self.range(m.fence.range));
        v["name"] = json!(m.name);
        if m.name.is_empty() {
            v["nested"] = true.into()
        }
        if let Some(reason) = m.rejected {
            v["rejected"] = json!({"name":m.fence.attrs["name"].trim(),"reason":match reason{NameError::Invalid=>"invalid",NameError::Taken=>"taken"}});
        }
        v
    }
    fn piece(&self, p: &Piece) -> Value {
        let mut v = json!({"slot":p.slot,"source":self.range(p.source),"indices":p.indices.clone().collect::<Vec<_>>(),
            "inner":p.inner.iter().map(|q|self.piece(q)).collect::<Vec<_>>()});
        if let Some(k) = p.fence {
            v["fence"] = k.into()
        }
        v
    }
    fn scope(&self, s: &Scope) -> Value {
        let mut headings = json!({});
        for (i, heading) in s.headings.iter().enumerate() {
            if let Some(h) = heading {
                headings[format!("h{}", i + 1)] = (*h).into()
            }
        }
        json!({"unassigned":s.unassigned,"firstHeadings":headings})
    }
    fn warning(&self, w: &SlotWarning) -> Value {
        let mut v = self.range(w.range);
        extend(&mut v, json!({"template":w.template,"fenceIndex":w.index,"kind":w.kind()}));
        use SlotProblem::*;
        let details = match &w.problem {
            TemplateUnknown | ModuleAsPage => json!({}),
            SpreadMismatch { fence, template_spread } => json!({"fence":fence,"templateSpread":template_spread}),
            SlotEmpty { frame } => json!({"frame":frame}),
            SlotUnknown { slot, frame } => json!({"slot":slot,"frame":frame}),
            ModuleUnknown { module, name, reason } => {
                json!({"module":module,"name":name,"reason":match reason{ModuleError::Unknown=>"unknown",ModuleError::NotModule=>"notModule",ModuleError::NoGroup=>"noGroup"}})
            }
            ModuleNameRejected { module, name, used, reason } => {
                json!({"module":module,"name":name,"used":used,"reason":match reason{NameError::Invalid=>"invalid",NameError::Taken=>"taken"}})
            }
            ModuleNested { module } => json!({"module":module}),
            RepeatOverflow { group, frame, item, max, flow_frame } => {
                json!({"group":group,"frame":frame,"item":item,"max":max,"flowFrame":flow_frame})
            }
            LookUnknown { look, frame, suggestion } => json!({"look":look,"frame":frame,"suggestion":suggestion}),
            _ => panic!("unhandled warning"),
        };
        extend(&mut v, details);
        fields(&mut v).retain(|_, x| !x.is_null());
        v
    }
    fn page(&self, p: &PageSource) -> Value {
        let mut v = self.fence(&p.fence);
        extend(&mut v, self.range(p.range));
        extend(&mut v, self.scope(&p.scope));
        let mut slots = json!({});
        let mut sources = json!({});
        for (key, slot) in &p.slots {
            slots[key] = json!(slot.indices);
            sources[key] = self.range(slot.source);
        }
        let modules = p
            .modules
            .iter()
            .map(|m| {
                let mut v = self.scope(&m.scope);
                extend(&mut v, json!({"start":m.blocks.start,"end":m.blocks.end-1,"fence":self.instance(&m.instance)}));
                v
            })
            .collect::<Vec<_>>();
        extend(
            &mut v,
            json!({"type":"composedPage","fenceIndex":p.index,"fence":self.range(p.fence.range),"spread":p.spread,"unclosed":p.unclosed,
            "slots":slots,"slotSources":sources,"tocRows":p.toc,"pieces":p.pieces.iter().map(|q|self.piece(q)).collect::<Vec<_>>(),
            "modules":modules,"nestedModules":p.nested.iter().map(|m|self.instance(m)).collect::<Vec<_>>()}),
        );
        v
    }
}
fn run(c: &ParsedChapter, source: &Source, design: &Catalog) -> Value {
    let base = c.front.body.utf16;
    let proj = Projection(base);
    let blocks = c
        .blocks()
        .enumerate()
        .map(|(i, b)| {
            let name = match &b.kind {
                BlockKind::Begin(n) | BlockKind::End(n) | BlockKind::Directive(n) => &**n,
                _ => "",
            };
            let r = c.range(i).unwrap().utf16();
            json!([b.kind.name(), name, r.start - base, r.end - base])
        })
        .collect::<Vec<_>>();
    let pages = c.composed_pages(source).unwrap();
    let trace = pages
        .iter()
        .filter_map(|p| {
            let plan = design.plan(c, p).unwrap()?;
            let stories = plan
                .stories
                .iter()
                .map(|s| {
                    let cap = s.cap_heading.and_then(|k| c.range(k)).map(|r| (r.start.utf16 - base).to_string());
                    json!({"head":s.head,"indices":s.indices,"cap":cap})
                })
                .collect::<Vec<_>>();
            let repeated = plan
                .template
                .groups()
                .iter()
                .any(|g| g["repeat"]["frames"].is_array())
                .then(|| plan.template.settings());
            Some(json!({"index":p.index,"stories":stories,"loose":plan.loose,"repeated":repeated}))
        })
        .collect::<Vec<_>>();
    let issues = c
        .diagnostics
        .iter()
        .filter(|d| d.source.is_none_or(|r| r.start.utf16 >= base))
        .map(|d| d.code)
        .collect::<Vec<_>>();
    json!({"offset":base,"trace":trace,"blocks":blocks,"issues":issues,
        "warnings":design.check_slots(&pages).unwrap().iter().map(|w|proj.warning(w)).collect::<Vec<_>>(),
        "looks":design.check_looks(&pages).iter().map(|w|proj.warning(w)).collect::<Vec<_>>(),
        "pages":pages.iter().map(|p|proj.page(p)).collect::<Vec<_>>()})
}
fn bench(parser: &mut Parser, source: &Source, config: &Value, design: &Catalog) -> Value {
    let mut time = timings::Recorder::default();
    let mut counts = [0usize; 3];
    let mut stories = 0;
    for i in 0..106 {
        if i == 5 {
            time = timings::Recorder::default()
        }
        let parsed = time.time("parse", || parser.read(0, source, config).unwrap());
        let pages = time.time("bind", || parsed.composed_pages(source).unwrap());
        let warnings = time.time("check", || design.check_slots(&pages).unwrap());
        let plans = time.time("plan", || {
            parsed
                .composed_pages(source)
                .unwrap()
                .iter()
                .filter_map(|page| design.plan(&parsed, page).unwrap())
                .collect::<Vec<_>>()
        });
        stories = plans.iter().map(|p| p.stories.len()).sum::<usize>();
        counts = [parsed.len(), pages.len(), warnings.len()];
    }
    json!({"counts":counts,"stories":stories,"timings":time.samples,"allocations":time.requests,"bytes":time.bytes})
}
fn main() {
    let measure = std::env::args().any(|a| a == "--time");
    let mut parser = Parser::new();
    for line in io::stdin().lock().lines() {
        let mut req: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let config = std::sync::Arc::new(req["config"].take());
        let source = Source::new(req["markdown"].as_str().unwrap());
        let design = Catalog::new(config.clone());
        if measure {
            println!("{}", json!({"key":req["key"],"data":bench(&mut parser,&source,&config,&design)}));
            continue;
        }
        let a = parser.fragment(0, &source).unwrap();
        let b = parser.read(0, &source, &config).unwrap();
        println!("{}", json!({"raw":run(&a,&source,&design),"chapter":run(&b,&source,&design)}));
    }
}
