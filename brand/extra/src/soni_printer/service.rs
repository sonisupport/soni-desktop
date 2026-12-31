//! Has the printer ready as long as somebody is connected who may print.

use super::{is_whole, port, port::Printer};
use crate::{
    platform::{get_current_process_session_id, is_installed, is_root},
    server::{
        on_printer_data,
        service::{EmptyExtraFieldService, GenericService, Service},
        somebody_can_print,
    },
};
use hbb_common::{log, ResultType};
use std::{
    thread,
    time::{Duration, Instant},
};

const STEP: Duration = Duration::from_millis(300);
/// So many steps between two looks at the default printer and at who is signed in here.
const LOOK: u32 = 3;
/// Windows can make our printer the default printer right after it came and right after it
/// printed. So long every step looks, and the steps are shorter.
const WATCHED: Duration = Duration::from_secs(10);
const SHORT_STEP: Duration = Duration::from_millis(100);
/// How long to wait when Windows has refused the printer.
const PAUSE: Duration = Duration::from_secs(60);

pub fn new(name: String) -> GenericService {
    let service = EmptyExtraFieldService::new(name, false);
    // Adding a printer needs the rights that only the installed app has.
    if is_installed() && is_root() {
        thread::spawn(port::at_start);
        GenericService::run(&service.clone(), run);
    }
    service.sp
}

/// Runs while somebody is connected.
fn run(service: EmptyExtraFieldService) -> ResultType<()> {
    let session = get_current_process_session_id().unwrap_or(0);
    let mut printer: Option<Printer> = None;
    let mut refused: Option<Instant> = None;
    let mut news: Option<Instant> = None;
    let mut step = 0;
    while service.ok() {
        let watched = news.map_or(false, |at| at.elapsed() < WATCHED);
        if watched || step % LOOK == 0 {
            // Nobody has to be signed in. Then there is nobody who could print either.
            let user = Some(session)
                .filter(|_| somebody_can_print())
                .and_then(|session| port::user_of(session).ok());
            match (user, &mut printer) {
                (Some(user), Some(ready)) if ready.is_for(&user) => ready.keep_default(),
                (_, Some(_)) => {
                    printer = None;
                    log::info!("The printer is gone.");
                }
                (Some(user), None) if refused.map_or(true, |at| at.elapsed() > PAUSE) => {
                    match Printer::add(user) {
                        Ok(ready) => {
                            log::info!("The printer is ready.");
                            printer = Some(ready);
                            refused = None;
                            news = Some(Instant::now());
                        }
                        Err(e) => {
                            log::error!("No printer: {e}");
                            refused = Some(Instant::now());
                        }
                    }
                }
                _ => {}
            }
        }
        while let Some((who, document)) = printer.as_ref().and_then(Printer::next) {
            log::info!("Printed here, {} bytes", document.len());
            news = Some(Instant::now());
            if document.len() >= port::MOST {
                // An empty one says that it was too large.
                on_printer_data(who, Vec::new());
            } else if is_whole(&document) {
                on_printer_data(who, document);
            } else {
                log::warn!("A document without an end is dropped.");
            }
        }
        step += 1;
        thread::sleep(if watched { SHORT_STEP } else { STEP });
    }
    Ok(())
}
