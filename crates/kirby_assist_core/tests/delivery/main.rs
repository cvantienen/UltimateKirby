#[path = "../support/mod.rs"]
mod support;
use kirby_assist_core as core_api;
#[path = "../support/delay.rs"]
mod delay;
#[path = "../unit/mapper_model.rs"]
mod mapper_model;
#[path = "../unit/mapper_taunts.rs"]
mod mapper_taunts;

mod all_button_bindings;
mod authored_up_b_sequences;
mod damage_survival;
mod delayed_play;
mod input_delivery;
mod ledge_defense_and_tech;
mod ledge_smash_delivery;
mod shield_up_b_fallback;
mod simple_auto;
mod spot_dodge;
mod tech_delivery;
mod tech_ledge_grab_delivery;
mod trip_followup;
