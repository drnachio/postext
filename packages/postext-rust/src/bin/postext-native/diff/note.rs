//! The summary of a `diff` as a note on the merge or pull request that a CI
//! job runs for. Later runs edit the same note, which starts with a marker.
//! The host, the request and the token come from the variables of the job.
use crate::{Failure, Result};
use serde_json::{Value, json};

/// GitLab and Azure DevOps hide a comment of HTML. Bitbucket prints it, but
/// not the definition of an empty link.
fn marker(host: &str) -> &'static str {
    if host == "bitbucket" { "[//]: # (postext-page-changes)" } else { "<!-- postext-page-changes -->" }
}

/// The text of a note: the marker, the summary and a link to the pictures.
fn body(host: &str, summary: &str, link: Option<&str>) -> String {
    let link = link.map_or_else(String::new, |url| {
        let verb = if url.contains("/artifacts/browse") { "browse" } else { "download" };
        format!("\nThe changed pages, before | after | what changed: [{verb}]({url})\n")
    });
    format!("{}\n{}\n{link}", marker(host), summary.trim_end_matches('\n'))
}

/// A part of an address.
fn part(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b.into());
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

/// The scheme and the host of an address.
fn origin(url: &str) -> &str {
    let start = url.find("://").map_or(0, |at| at + 3);
    let end = url[start..].find(['/', '?', '#']).map_or(url.len(), |at| start + at);
    &url[..end]
}

fn base64(data: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let bits = (0..3).fold(0u32, |n, i| n << 8 | u32::from(chunk.get(i).copied().unwrap_or(0)));
        for i in 0..4 {
            let digit = SET[(bits >> (18 - 6 * i) & 63) as usize];
            out.push(if i <= chunk.len() { digit.into() } else { '=' });
        }
    }
    out
}

/// The notes of a request.
struct Target {
    host: &'static str,
    notes: String,
    header: (&'static str, String),
}

/// A note of an earlier run. In Azure DevOps it is the first of a thread.
struct Note {
    id: String,
    text: String,
}

impl Target {
    /// Read the variables of the job, or tell which one is missing.
    fn read(host: &str, var: impl Fn(&str) -> Option<String>) -> std::result::Result<Self, String> {
        let var = |name: &str| var(name).filter(|value| !value.is_empty());
        let all = |names: &[&str]| names.iter().map(|name| var(name)).collect::<Option<Vec<_>>>();
        let base = |url: &str| url.trim_end_matches('/').to_owned();
        match host {
            "gitlab" => {
                let place = all(&["CI_API_V4_URL", "CI_PROJECT_ID", "CI_MERGE_REQUEST_IID"])
                    .ok_or("not a merge request pipeline (CI_MERGE_REQUEST_IID is unset)")?;
                let token = var("POSTEXT_GITLAB_TOKEN").ok_or("POSTEXT_GITLAB_TOKEN is unset (a project or group access token with the api scope; CI_JOB_TOKEN cannot write notes)")?;
                let (project, id) = (part(&place[1]), part(&place[2]));
                let notes = format!("{}/projects/{project}/merge_requests/{id}/notes", base(&place[0]));
                Ok(Self { host: "gitlab", notes, header: ("PRIVATE-TOKEN", token) })
            }
            "bitbucket" => {
                let place = all(&["BITBUCKET_WORKSPACE", "BITBUCKET_REPO_SLUG", "BITBUCKET_PR_ID"])
                    .ok_or("not a pull request pipeline (BITBUCKET_PR_ID is unset)")?;
                let token = var("POSTEXT_BITBUCKET_TOKEN").ok_or("POSTEXT_BITBUCKET_TOKEN is unset (a repository access token, or an API token with POSTEXT_BITBUCKET_USER)")?;
                let api = var("POSTEXT_BITBUCKET_API").unwrap_or_else(|| "https://api.bitbucket.org/2.0".into());
                let [space, repo, id] = [0, 1, 2].map(|i| part(&place[i]));
                let notes = format!("{}/repositories/{space}/{repo}/pullrequests/{id}/comments", base(&api));
                let access = match var("POSTEXT_BITBUCKET_USER") {
                    Some(user) => format!("Basic {}", base64(format!("{user}:{token}").as_bytes())),
                    None => format!("Bearer {token}"),
                };
                Ok(Self { host: "bitbucket", notes, header: ("Authorization", access) })
            }
            _ => {
                let project = var("SYSTEM_TEAMPROJECTID").or_else(|| var("SYSTEM_TEAMPROJECT"));
                let place = all(&["SYSTEM_COLLECTIONURI", "BUILD_REPOSITORY_ID", "SYSTEM_PULLREQUEST_PULLREQUESTID"])
                    .zip(project)
                    .ok_or("not a pull request build (SYSTEM_PULLREQUEST_PULLREQUESTID is unset)")?;
                let token = var("SYSTEM_ACCESSTOKEN").ok_or("SYSTEM_ACCESSTOKEN is unset (map it into the step: env: SYSTEM_ACCESSTOKEN: $(System.AccessToken))")?;
                let (place, project) = (place.0, part(&place.1));
                let (repo, id) = (part(&place[1]), part(&place[2]));
                let notes =
                    format!("{}/{project}/_apis/git/repositories/{repo}/pullRequests/{id}/threads", base(&place[0]));
                Ok(Self { host: "azure", notes, header: ("Authorization", format!("Bearer {token}")) })
            }
        }
    }

    fn url(&self, path: &str) -> String {
        let version = if self.host == "azure" { "?api-version=7.1" } else { "" };
        format!("{}{path}{version}", self.notes)
    }

    /// The notes that carry the marker, in order.
    fn earlier(&self, call: &mut Call<'_>) -> Result<Vec<Note>> {
        let mut out = Vec::new();
        let mut add = |id: &Value, prefix: &str, text: &Value| {
            let text = text.as_str().unwrap_or_default();
            if text.starts_with(marker(self.host)) {
                out.push(Note { id: format!("{prefix}{id}"), text: text.to_owned() });
            }
        };
        let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
        match self.host {
            "gitlab" => {
                let mut page = String::from("1");
                while !page.is_empty() {
                    let url = format!("{}?per_page=100&sort=asc&page={}", self.notes, part(&page));
                    let (notes, next) = call("GET", &url, None)?;
                    for note in list(&notes) {
                        add(&note["id"], "", &note["body"]);
                    }
                    page = next;
                }
            }
            "bitbucket" => {
                let mut next = Some(format!("{}?pagelen=100", self.notes));
                while let Some(url) = next {
                    let (page, _) = call("GET", &url, None)?;
                    for note in list(&page["values"]).iter().filter(|note| note["deleted"] != true) {
                        add(&note["id"], "", &note["content"]["raw"]);
                    }
                    next = page["next"].as_str().map(str::to_owned);
                    // The token goes to no other address.
                    if next.as_ref().is_some_and(|url| origin(url) != origin(&self.notes)) {
                        return Err(Failure::new("the next page of comments is on another host"));
                    }
                }
            }
            _ => {
                let (threads, _) = call("GET", &self.url(""), None)?;
                for thread in list(&threads["value"]).iter().filter(|thread| thread["isDeleted"] != true) {
                    let first = &thread["comments"][0];
                    if first["isDeleted"] != true {
                        add(&first["id"], &format!("{}/comments/", thread["id"]), &first["content"]);
                    }
                }
            }
        }
        Ok(out)
    }

    fn content(&self, text: &str, new: bool) -> Value {
        match self.host {
            "gitlab" => json!({"body":text}),
            "bitbucket" => json!({"content":{"raw":text}}),
            // An active thread with a comment of text.
            _ if new => json!({"comments":[{"parentCommentId":0, "content":text, "commentType":1}], "status":1}),
            _ => json!({"content":text}),
        }
    }
}

/// Send a request. Returns the data and the page of a list that follows.
type Call<'a> = dyn FnMut(&str, &str, Option<&Value>) -> Result<(Value, String)> + 'a;

fn put(target: &Target, text: &str, changed: bool, call: &mut Call<'_>) -> Result<Value> {
    let done = |action: &str| Ok(json!({"action":action, "url":target.notes}));
    if let Some(last) = target.earlier(call)?.pop() {
        if last.text == text {
            return Ok(json!({"action":"skipped", "reason":"the note already says this", "url":target.notes}));
        }
        let method = if target.host == "azure" { "PATCH" } else { "PUT" };
        call(method, &target.url(&format!("/{}", last.id)), Some(&target.content(text, false)))?;
        return done("updated");
    }
    if !changed {
        return Ok(json!({"action":"skipped", "reason":"no page changed"}));
    }
    call("POST", &target.url(""), Some(&target.content(text, true)))?;
    done("posted")
}

/// Put the summary on the request. A request that changes no page gets no
/// note, but a note of an earlier run is still edited.
pub fn post(host: &str, summary: &str, link: Option<&str>, changed: bool) -> Result<Value> {
    let target = match Target::read(host, |name| std::env::var(name).ok()) {
        Ok(target) => target,
        Err(reason) => return Ok(json!({"action":"skipped", "reason":reason})),
    };
    send(&target, &body(host, summary, link), changed)
}

fn send(target: &Target, text: &str, changed: bool) -> Result<Value> {
    use std::time::Duration;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        // A redirection would take the token elsewhere.
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .into();
    let (name, value) = (target.header.0, target.header.1.as_str());
    put(target, text, changed, &mut |method, url, data| {
        let place = url.split('?').next().unwrap_or_default();
        let fail = |e: &dyn std::fmt::Display| Failure::new(format!("{method} {place}: {e}"));
        let answer = match data {
            None => agent.get(url).header(name, value).call(),
            Some(data) => {
                let request = match method {
                    "PUT" => agent.put(url),
                    "PATCH" => agent.patch(url),
                    _ => agent.post(url),
                };
                request.header(name, value).content_type("application/json").send(data.to_string())
            }
        };
        let mut answer = answer.map_err(|e| fail(&e))?;
        let status = answer.status();
        let next = answer.headers().get("x-next-page").and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned();
        let text = answer.body_mut().read_to_string();
        if !status.is_success() {
            let text: String = text.unwrap_or_default().chars().take(200).collect();
            return Err(fail(&format!("HTTP {} {text}", status.as_u16()).trim_end()));
        }
        // Only a list has an answer to read.
        let data = if data.is_none() { serde_json::from_str(&text.map_err(|e| fail(&e))?)? } else { Value::Null };
        Ok((data, next))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GITLAB: [(&str, &str); 4] = [
        ("CI_API_V4_URL", "https://git.example/api/v4/"),
        ("CI_PROJECT_ID", "42"),
        ("CI_MERGE_REQUEST_IID", "7"),
        ("POSTEXT_GITLAB_TOKEN", "secret"),
    ];
    const BITBUCKET: [(&str, &str); 4] = [
        ("BITBUCKET_WORKSPACE", "ws"),
        ("BITBUCKET_REPO_SLUG", "a book"),
        ("BITBUCKET_PR_ID", "12"),
        ("POSTEXT_BITBUCKET_TOKEN", "tok"),
    ];
    const AZURE: [(&str, &str); 5] = [
        ("SYSTEM_COLLECTIONURI", "https://dev.example/org/"),
        ("SYSTEM_TEAMPROJECT", "Books"),
        ("BUILD_REPOSITORY_ID", "repo"),
        ("SYSTEM_PULLREQUEST_PULLREQUESTID", "31"),
        ("SYSTEM_ACCESSTOKEN", "sat"),
    ];

    fn target(host: &str, vars: &[(&str, &str)]) -> std::result::Result<Target, String> {
        Target::read(host, |name| vars.iter().find(|v| v.0 == name).map(|v| v.1.to_owned()))
    }

    /// Answer with a list of pages. Returns the result and the requests.
    fn exchange(target: &Target, changed: bool, pages: &[(Value, &str)]) -> (Result<Value>, Vec<String>) {
        let mut asked = Vec::new();
        let mut pages = pages.iter();
        let text = body(target.host, "### New\n\n", None);
        let result = put(target, &text, changed, &mut |method, url, data| {
            asked.push(format!(
                "{method} {}{}",
                url.replace(&target.notes, "~"),
                data.map_or_else(String::new, |d| format!(" {d}"))
            ));
            Ok(if data.is_none() {
                pages.next().map(|p| (p.0.clone(), p.1.to_owned())).unwrap()
            } else {
                Default::default()
            })
        });
        (result, asked)
    }

    #[test]
    fn a_request_has_one_note() {
        let git = target("gitlab", &GITLAB).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(git.notes, "https://git.example/api/v4/projects/42/merge_requests/7/notes");
        let old = format!("{}\nold", marker("gitlab"));
        let first = "GET ~?per_page=100&sort=asc&page=1";
        let new = json!({"body":"<!-- postext-page-changes -->\n### New\n"});
        let (made, asked) = exchange(&git, true, &[(json!([{"id":1, "body":"Fine"}]), "")]);
        assert_eq!(
            (made.ok().unwrap()["action"].clone(), asked),
            (json!("posted"), vec![first.into(), format!("POST ~ {new}")])
        );
        let pages = [(json!([{"id":3, "body":old}]), "2"), (json!([{"id":5, "body":old}, {"id":6, "body":"yes"}]), "")];
        let (made, asked) = exchange(&git, false, &pages);
        assert_eq!(
            (made.ok().unwrap()["action"].clone(), asked[2].clone()),
            (json!("updated"), format!("PUT ~/5 {new}"))
        );
        let (made, asked) = exchange(&git, false, &[(json!([]), "")]);
        assert_eq!((made.ok().unwrap(), asked.len()), (json!({"action":"skipped", "reason":"no page changed"}), 1));
        let same = json!([{"id":5, "body":new["body"]}]);
        let (made, asked) = exchange(&git, true, &[(same, "")]);
        assert_eq!((made.ok().unwrap()["reason"].clone(), asked.len()), (json!("the note already says this"), 1));
    }

    #[test]
    fn each_host_has_its_own_requests() {
        let mut vars = BITBUCKET.to_vec();
        let bit = target("bitbucket", &vars).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(bit.notes, "https://api.bitbucket.org/2.0/repositories/ws/a%20book/pullrequests/12/comments");
        assert_eq!(bit.header.1, "Bearer tok");
        let note = |id: u32, deleted: bool| json!({"id":id, "deleted":deleted, "content":{"raw":marker("bitbucket")}});
        let next = format!("{}?page=2", bit.notes);
        let pages = [(json!({"values":[note(1, true)], "next":next}), ""), (json!({"values":[note(2, false)]}), "")];
        let (_, asked) = exchange(&bit, true, &pages);
        assert_eq!(asked[1], "GET ~?page=2");
        assert_eq!(asked[2], format!("PUT ~/2 {}", json!({"content":{"raw":body("bitbucket", "### New", None)}})));
        let away = [(json!({"values":[], "next":"https://elsewhere.example/"}), "")];
        assert!(exchange(&bit, true, &away).0.is_err());
        vars.push(("POSTEXT_BITBUCKET_USER", "me"));
        assert_eq!(target("bitbucket", &vars).ok().unwrap().header.1, "Basic bWU6dG9r");

        let azure = target("azure", &AZURE).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(azure.notes, "https://dev.example/org/Books/_apis/git/repositories/repo/pullRequests/31/threads");
        let thread = json!({"value":[{"id":8, "comments":[{"id":1, "content":marker("azure")}, {"id":2}]}]});
        let (_, asked) = exchange(&azure, true, &[(thread, "")]);
        assert_eq!(asked[0], "GET ~?api-version=7.1");
        assert!(asked[1].starts_with("PATCH ~/8/comments/1?api-version=7.1 {\"content\":"), "{asked:?}");
        let (_, asked) = exchange(&azure, true, &[(json!({"value":[]}), "")]);
        assert!(asked[1].contains("\"commentType\":1") && asked[1].contains("\"status\":1"), "{asked:?}");
    }

    #[test]
    fn a_job_without_its_variables_sends_nothing() {
        let missing = |host: &str, vars: &[(&str, &str)]| target(host, vars).err().unwrap();
        assert!(missing("gitlab", &GITLAB[..2]).contains("not a merge request pipeline"));
        assert!(missing("gitlab", &GITLAB[..3]).contains("CI_JOB_TOKEN cannot write notes"));
        assert!(missing("bitbucket", &BITBUCKET[..3]).contains("POSTEXT_BITBUCKET_TOKEN is unset"));
        assert!(missing("azure", &AZURE[..4]).contains("$(System.AccessToken)"));
        let text = body("gitlab", "S\n", Some("https://git.example/artifacts/browse/p"));
        assert!(text.ends_with(
            "S\n\nThe changed pages, before | after | what changed: [browse](https://git.example/artifacts/browse/p)\n"
        ));
        assert_eq!((base64(b"a"), base64(b"ab"), base64(b"abc")), ("YQ==".into(), "YWI=".into(), "YWJj".into()));
    }
}
