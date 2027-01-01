//! The tools Claude sees.

use crate::session::finish::CheckMix;
use crate::session::ideas::{LayOut, Remember, SuggestPattern};
use crate::session::recreate::{BuildFrom, Clip, MatchSound, Reference};
use crate::session::track::*;
use crate::session::*;
use crate::{lock, Shared};
use base64::Engine;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, ServerHandler};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::sync::Arc;

const GUIDE: &str = "TranceMakr is a sound workshop. The person has no technical knowledge: they describe the sound in their head and you make it, from simple waves upward.

How to work:
- Start with get_project. Edits need the current revision number.
- Make one change at a time, then ask what they think. Every edit plays itself.
- Prefer shape_sound with words from list_words. Use set_controls when no word fits.
- Pass their own words as `said`; it becomes the sound's history.
- To make a related sound, create_sound with `from`. A child follows later changes to its parent except where it overrides them.
- When a request is vague or could mean two things, use make_variations and let them pick.
- You cannot hear. Use the measurements and analyze's picture to check, and never claim something sounds good.
- Talk about what it sounds like, not about controls, unless they ask.

Building a track:
- get_track first. Start small: one section with kick and bass, then grow it.
- write_pattern with `steps` for drums and bass rhythms, `notes` for melodies and chords. Keep bass off the kick's beats.
- set_arrangement lays out sections (trance usually uses multiples of 8 bars: intro, groove, breakdown, build, drop, outro). Then write patterns into each.
- automate gives movement: open a lowpass through a build. add_transition places risers, rolls and booms.
- Ask for their ideas first. Offer a melody or bassline only if they want one, or as variations.
- When the arrangement is there, check_mix and act on what it finds with set_mix and set_master, a little at a time. Then export (club is loudest; streaming for Spotify and the like).
- get_project reports their_taste. Lean towards it, and use remember when they tell you something lasting about what they like.
- suggest_pattern gives starting points; offer them, do not impose them. lay_out gives a whole song shape in a style.
- To make one sound take on the movement of another (a vocoder), set_controls with op vocode: with that sound's name, mix 0-1. It works best with a bright, rich sound shaped by a talking or rhythmic one.
- To work from a track of theirs: analyse_track, then build_from_track (it replaces the arrangement, so say so first). To copy a sound, ask where it plays on its own (start in seconds and how long), confirm with hear_reference, then match_sound. You cannot hear: report the numbers plainly and let them judge. Recreations are for their own use; releasing someone else's melody needs permission.
- Sounds whose names contain \"kick\" make the others duck, if their pump is on.";

fn schema<T: JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(T)).unwrap_or_else(|_| json!({"type": "object"}))
}

fn nothing() -> Value {
    json!({"type": "object", "properties": {}})
}

pub fn tools() -> Vec<Tool> {
    let list: Vec<(&str, &str, Value)> = vec![
        (
            "get_project",
            "Sounds, family tree, revision and recent changes.",
            nothing(),
        ),
        (
            "get_sound",
            "Every step and setting of one sound.",
            schema::<Named>(),
        ),
        (
            "list_words",
            "The plain words shape_sound understands.",
            nothing(),
        ),
        (
            "create_sound",
            "Make a new sound, from a bare sine or from another sound, and play it.",
            schema::<CreateSound>(),
        ),
        (
            "shape_sound",
            "Change a sound using plain words, and play it.",
            schema::<ShapeSound>(),
        ),
        (
            "set_controls",
            "Change exact controls of a sound, and play it.",
            schema::<SetControls>(),
        ),
        (
            "remove_step",
            "Take one step out of a sound's history.",
            schema::<RemoveStep>(),
        ),
        (
            "set_block",
            "Switch a whole stage of a sound (start, shape, chop, colour, space, captured) off or on.",
            schema::<SetBlock>(),
        ),
        (
            "delete_sound",
            "Delete a sound (undo restores it).",
            schema::<DeleteSound>(),
        ),
        ("get_track", "Sections, which sounds play where, levels and changes over time.", nothing()),
        ("get_pattern", "The notes a sound plays in a section.", schema::<GetPattern>()),
        ("set_arrangement", "Lay out, rename, resize or reorder the sections, and set tempo.", schema::<SetArrangement>()),
        ("write_pattern", "Set what a sound plays in a section, and hear it.", schema::<WritePattern>()),
        ("clear_pattern", "Take a sound out of a section or the whole track.", schema::<ClearPattern>()),
        ("set_mix", "Volume, position, tone, punch, reverb and echo of one sound in the track.", schema::<SetMix>()),
        ("set_master", "Group faders (drums, bass, music, effects) and the tone and glue of the whole mix.", schema::<SetMaster>()),
        ("check_mix", "Listen over the whole track and say what is off, optionally against a reference track.", schema::<CheckMix>()),
        ("automate", "Change volume or brightness steadily through a section.", schema::<SetRamp>()),
        ("add_transition", "Add a riser, fall, impact, roll or reverse cymbal around a section.", schema::<AddTransition>()),
        ("lay_out", "Set up the sections and tempo of a style: uplifting, progressive, psy or tech.", schema::<LayOut>()),
        ("suggest_pattern", "Write a bassline, chords, arpeggio or melody idea into a section.", schema::<SuggestPattern>()),
        ("remember", "Note something about their taste, to use in every project.", schema::<Remember>()),
        ("analyse_track", "Read a reference track: tempo, key, sections, kick and bass rhythm.", schema::<Reference>()),
        ("build_from_track", "Replace the arrangement with one laid out like a reference track, with a starting kick and bass.", schema::<BuildFrom>()),
        ("hear_reference", "Play a short stretch of a reference track.", schema::<Clip>()),
        ("match_sound", "Make a new sound as close as possible to a short stretch of a reference where it plays on its own.", schema::<MatchSound>()),
        (
            "analyze",
            "Measurements and a picture of one note of a sound.",
            schema::<Named>(),
        ),
        (
            "play",
            "Play a sound, a section, the whole track, the version before the last change, or a variation.",
            schema::<Play>(),
        ),
        ("stop", "Stop playing.", nothing()),
        (
            "make_variations",
            "Offer two to four versions and play them, without changing anything yet.",
            schema::<MakeVariations>(),
        ),
        (
            "choose_variation",
            "Keep one of the variations.",
            schema::<ChooseVariation>(),
        ),
        ("undo", "Undo the last change.", nothing()),
        ("redo", "Redo what was undone.", nothing()),
        (
            "list_history",
            "Recent changes and the words that asked for them.",
            nothing(),
        ),
        ("list_projects", "Saved projects.", nothing()),
        (
            "open_project",
            "Open a project, or create it.",
            schema::<OpenProject>(),
        ),
        (
            "export",
            "Save the finished track (mastered) or one sound, as WAV, FLAC or MP3, in the projects folder.",
            schema::<Export>(),
        ),
    ];
    list.into_iter()
        .map(|(name, description, schema)| {
            let object = schema.as_object().cloned().unwrap_or_default();
            Tool::new(name, description, Arc::new(object))
        })
        .collect()
}

fn args<T: DeserializeOwned>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("those arguments don't fit: {e}"))
}

pub fn dispatch(session: &mut Session, name: &str, input: Value) -> Outcome {
    match name {
        "get_project" => session.get_project(),
        "get_sound" => session.get_sound(args(input)?),
        "list_words" => session.list_words(),
        "create_sound" => session.create_sound(args(input)?),
        "shape_sound" => session.shape_sound(args(input)?),
        "set_controls" => session.set_controls(args(input)?),
        "remove_step" => session.remove_step(args(input)?),
        "set_block" => session.set_block(args(input)?),
        "delete_sound" => session.delete_sound(args(input)?),
        "get_track" => session.get_track(),
        "get_pattern" => session.get_pattern(args(input)?),
        "set_arrangement" => session.set_arrangement(args(input)?),
        "write_pattern" => session.write_pattern(args(input)?),
        "clear_pattern" => session.clear_pattern(args(input)?),
        "set_mix" => session.set_mix(args(input)?),
        "set_master" => session.set_master(args(input)?),
        "check_mix" => session.check_mix(args(input)?),
        "automate" => session.automate(args(input)?),
        "add_transition" => session.add_transition(args(input)?),
        "lay_out" => session.lay_out(args(input)?),
        "suggest_pattern" => session.suggest_pattern(args(input)?),
        "remember" => session.remember(args(input)?),
        "analyse_track" => session.analyse_track(args(input)?),
        "build_from_track" => session.build_from_track(args(input)?),
        "hear_reference" => session.hear_reference(args(input)?),
        "match_sound" => session.match_sound(args(input)?),
        "analyze" => session.analyze(args(input)?),
        "play" => session.play(args(input)?),
        "stop" => session.stop(),
        "make_variations" => session.make_variations(args(input)?),
        "choose_variation" => session.choose_variation(args(input)?),
        "undo" => session.undo(),
        "redo" => session.redo(),
        "list_history" => session.list_history(),
        "list_projects" => session.list_projects(),
        "open_project" => session.open_project(args(input)?),
        "export" => session.export(args(input)?),
        other => Err(format!("there is no tool called '{other}'")),
    }
}

pub fn info() -> ServerConfig {
    ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(GUIDE)
}

#[derive(Clone)]
pub struct Server(pub Shared);

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        info()
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(tools()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let shared = self.0.clone();
        let input = Value::Object(request.arguments.unwrap_or_default());
        // Rendering takes a moment; keep the connection responsive.
        let outcome =
            tokio::task::spawn_blocking(move || dispatch(&mut lock(&shared), &request.name, input))
                .await
                .map_err(|_| ErrorData::internal_error("that request crashed", None))?;
        Ok(match outcome {
            Ok(reply) => {
                let mut content = vec![ContentBlock::text(reply.text)];
                if let Some(png) = reply.picture {
                    let data = base64::engine::general_purpose::STANDARD.encode(png);
                    content.push(ContentBlock::image(data, "image/png"));
                }
                CallToolResult::success(content)
            }
            // Errors go back as results so Claude can read and correct them.
            Err(message) => CallToolResult::error(vec![ContentBlock::text(message)]),
        }
        .into())
    }
}
