use car_deploy::request::*;
use car_deploy::outcome::{Outcome,Rollback,Failure,SetupResult,Success,Watcher};
use car_deploy::output::{Detail,Message,Name,Revision,Step,Stream,Progress,Window,refusal,is_count};
use car_deploy::plan::{Fact,INSTALL,REMOVE};

fn parse<'a>(args:&[&'a str],now:&ObservedHome<'_>)->Result<Asked<'a>,Refusal<'a>>{
    Request::parse(Origin::Script{expected:None,updating:false,confirmation:None},
        args,Archive{edition:Edition::Standard,version:"2"},now,Answers::default())
}

#[test]
fn entry_points_and_defaults(){
    let now=ObservedHome::default();
    let Asked::Transaction(r)=parse(&[],&now).unwrap() else{panic!()};
    assert_eq!(r.operation(),Operation::Install(Edition::Standard));
    assert_eq!(r.plugin(),"codex-auto-resume");
    assert!(!r.skip_startup());
    assert_eq!(r.desktop(),Desktop::Preserve);
    for words in [&["-SkipStartup"][..],&["-PluginName","-skipstartup"]] {
        let Asked::Transaction(r)=parse(words,&now).unwrap() else{panic!()};
        assert!(r.skip_startup());
        assert_eq!(r.plugin(),"codex-auto-resume");
    }
    let Asked::Transaction(r)=parse(&["-Silent","-Purge","-DeleteSavedAccounts"],&now).unwrap()
        else{panic!()};
    assert!(r.warn_accounts());
    assert_eq!(r.operation(),Operation::Install(Edition::Standard));
    let d=r.display();
    assert!(!d.prompt()&&!d.pause()&&!d.window()&&!d.open_after_success());
    for (words,mode) in [(&["-UNINSTALL"][..],Removal::Keep),
                         (&["-Uninstall","-Purge","-Silent"],Removal::Purge)]{
        let Asked::Transaction(r)=parse(words,&now).unwrap() else{panic!()};
        assert_eq!(r.operation(),Operation::Remove(mode));
    }
    for (version,expected) in [("2",Operation::Repair(Edition::Standard)),
        ("1",Operation::Update(Edition::Standard))]{
        let home=ObservedHome{version,edition:Some(Edition::Standard),..Default::default()};
        let Asked::Transaction(r)=parse(&[],&home).unwrap() else{panic!()};
        assert_eq!(r.operation(),expected);
    }
    let other=ObservedHome{edition:Some(Edition::Advanced),..Default::default()};
    let Asked::Transaction(r)=parse(&["-AllowEditionChange","-DeleteSavedAccounts"],&other).unwrap()
        else{panic!()};
    assert_eq!(r.operation(),Operation::ToStandard{delete_accounts:true});
}

#[test]
fn every_refusal_code(){
    let other=ObservedHome{edition:Some(Edition::Advanced),..Default::default()};
    for (words,expected,code) in [
        (&["-DesktopShortcut","-NoDesktopShortcut"][..],Refusal::Desktop,1),
        (&["-MarketplaceName","wrong"],Refusal::Marketplace,1),
        (&["-Quiet"],Refusal::Parameter("Quiet"),1),
        (&["-Force"],Refusal::Parameter("Force"),1),
        (&["-Silent","-SILENT"],Refusal::Duplicate("Silent"),1),
        (&["-PluginName"],Refusal::Missing("PluginName"),1),
        (&[],Refusal::Change(Edition::Standard),14),
    ]{
        let refusal=parse(words,&other).err().unwrap();
        assert_eq!(refusal,expected);
        assert_eq!(Outcome::Refused(refusal).code(),code);
    }
    assert_eq!(Refusal::Busy.code(),1);
    assert_eq!(Refusal::Changed.code(),1);
    assert_eq!(Refusal::RemovalChanged.code(),1);
    assert_eq!(Refusal::Desktop.messages()[0].line().text,
        "  [x]  -DesktopShortcut and -NoDesktopShortcut ask for opposite things; nothing was changed.");
    assert_eq!(Refusal::Marketplace.messages()[0].line().text,
        "Only the Codex Auto Resume marketplace can be installed or removed.");
}

fn setup<'a>(args:&[&'a str])->Result<Asked<'a>,Refusal<'a>>{
    Request::parse(Origin::Setup{expected:None},args,Archive{edition:Edition::Standard,version:"1"},
        &ObservedHome::default(),Answers::default())
}

#[test]
fn handover_is_not_a_script(){
    for args in [&[][..],&["-Answers","-Handover","update"],&["-Handover"],
        &["-Handover","bad"],&["-Edition","bad"],&["-Answers","-Uninstall"]]{
        assert_eq!(setup(args).err().unwrap().code(),2);
    }
    assert_eq!(setup(&["-Answers","-Edition","Advanced"]).err().unwrap().code(),14);
    assert!(matches!(setup(&["-Answers"]),Ok(Asked::AnswersOnly)));
    assert!(matches!(setup(&["-Handover","another"]),Err(Refusal::Changed)));
    assert!(matches!(setup(&["-HANDOVER","Install"]),Ok(Asked::Transaction(_))));
}

#[test]
fn confirmation_and_expected_home(){
    let now=ObservedHome{edition:Some(Edition::Standard),version:"1",manifest:"1",..Default::default()};
    let e=ExpectedHome{edition:now.edition,version:"1",manifest:Some("1"),pending:None};
    assert!(e.matches(&now));
    assert!(!ExpectedHome{pending:Some("changed"),..e}.matches(&now));
    for (proof,ok) in [("1-2-3|0|0|standard|1|0|1",true),("1-2|0|0|standard|1|0|1",false),
        ("1-2-3|0|0|standard|1|0|0",false)]{
        let result=Request::parse(Origin::Script{updating:false,expected:None,confirmation:Some(proof)},
            &["-Uninstall","-Purge"],Archive{version:"2",edition:Edition::Standard},&now,Answers::default());
        assert_eq!(result.is_ok(),ok);
    }
}

#[test]
fn answers_are_consumed_once(){
    let t="0123456789abcdef0123456789abcdef";
    assert!(Claim::matched(t,false,true).is_none());
    assert!(Claim::matched(t,true,false).is_none());
    assert!(Claim::matched(&t.to_uppercase(),true,true).is_none());
    let answers=Answers{claim:Claim::matched(t,true,true),progress:true,sign_in_answered:true};
    let Asked::Transaction(mut r)=Request::parse(Origin::Setup{expected:None},
        &["-Handover","install","-Silent"],Archive{version:"1",edition:Edition::Standard},
        &ObservedHome::default(),answers).unwrap() else{panic!()};
    assert!(r.display().progress);
    assert_eq!(r.answers().unwrap().claim.unwrap().consume(),t.as_bytes());
    assert!(r.answers().is_none());
}

#[test]
fn phase_neighbours(){
    for (plan,count,end) in [(&INSTALL,14,Fact::Settled),(&REMOVE,10,Fact::ProvenanceRetired)]{
        assert_eq!(plan.0.len(),count);
        assert_eq!(plan.0.first().unwrap().before,Fact::Locked);
        for pair in plan.0.windows(2){assert_eq!(pair[0].after,pair[1].before);}
        assert_eq!(plan.0.last().unwrap().after,end);
    }
}

#[test]
fn counts_are_bounded_and_do_not_reach_the_log(){
    let mut p=Progress::default();
    for step in [Step::Files,Step::Plugin,Step::Setup,Step::Doctor,Step::RemoveFiles]{
        assert!(p.count(false,step,10,10).is_none());
        assert!(p.count(true,step,1,0).is_none());
        let events:Vec<_>=(-1..=1001).filter_map(|d|p.count(true,step,d,1000)).collect();
        assert_eq!(events.len(),100);
        assert!(events.iter().all(|e|e.line().log().is_none()));
        assert!(p.count(true,step,2,1).is_none());
    }
    assert!(is_count("    progress: setup 0/3"));
    for bad in ["3/0","-1/3","4/3","1/3 extra","1//2","1/ 2"]{
        assert!(!is_count(&format!("progress: setup {bad}")));
    }
    let line=Message::Engine(Detail("한글 🦀")).line();
    assert_eq!(line.stream,Stream::Out);
    assert_eq!(line.wire().as_bytes(),"    한글 🦀\r\n".as_bytes());
    assert_eq!(line.log().unwrap(),"    한글 🦀\n");
    assert_eq!(Message::Binding(Name("Quiet")).line().stream,Stream::Error);
}

#[test]
fn reader_protocols(){
    let source=include_str!("../../car-installer/src/progress.rs");
    for (mode,window) in [("Install",Window::Install),("Update",Window::Update),
                           ("Uninstall",Window::Uninstall)]{
        let mut table=source.split(&format!("Mode::{mode} => &[")).nth(1).unwrap()
            .split("],").next().unwrap().replace([' ','\n','\r'],"");
        for (prefix,at,key) in window.prefixes(){
            let entry=format!("(\"{}\",0.{at:02},\"{key}\"",prefix.replace(' ',""));
            table=table.strip_prefix(&entry).unwrap().trim_start_matches([',',')']).into();
        }
        assert!(table.is_empty());
    }
    assert_eq!(Window::Update.milestone("  Installing program files").unwrap().1,35);
    assert_eq!(Message::WindowEnd(14).line().text,"codex-auto-resume-setup: ended 14");
    assert_eq!(Message::Ended(1).line().text,"The installer ended with code 1.");
}

#[allow(dead_code)]
#[path="../../car-installer/src/lines.rs"]
mod reader;

#[test]
fn qualified_results_and_notices(){
    for code in [0,2,4,5]{assert!(SetupResult::try_from(code).is_ok());}
    assert!(SetupResult::try_from(3).is_err());
    for code in [0,2,3,5,225,226,1260,4551,555]{
        let actual=refusal(Name("a.exe"),code).line().text;
        assert_eq!(actual,reader::refusal("a.exe",code,false)[0]);
    }
    for (watch,need) in [(Watcher::Running,false),(Watcher::Unconfirmed,true),
        (Watcher::LeftStopped,false),(Watcher::StartedAgain,false),(Watcher::PreviousFinishing,true)]{
        let end=Outcome::Installed(Success::Existing(Revision::Update,watch),None);
        assert_eq!(end.code(),0);
        assert_eq!(end.needs_repair(),need);
        let mut notices=reader::Notices::default();
        for message in end.last(){notices.read(&message.line().text);}
        assert_eq!(notices.unconfirmed,matches!(watch,Watcher::Unconfirmed));
        assert_eq!(notices.previous_running,matches!(watch,Watcher::PreviousFinishing));
        assert_eq!(notices.left_stopped,matches!(watch,Watcher::LeftStopped));
        assert_eq!(notices.started_again,matches!(watch,Watcher::StartedAgain));
    }
    for result in [Rollback::Restored,Rollback::KeptNew,Rollback::Partial,Rollback::Unregistered]{
        let end=Outcome::Failed(Failure::Rollback(result));
        assert_eq!(end.code(),1);
        assert_eq!(end.needs_repair(),!matches!(result,Rollback::Restored));
    }
}
