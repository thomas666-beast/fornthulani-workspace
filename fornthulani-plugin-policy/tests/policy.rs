use fornthulani::ThulaniError;
use fornthulani_plugin_policy::{Ability, Decision, Gate, Policy};
use std::sync::Mutex;

// The registry is global: run the tests one after the other.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    let g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    Gate::forget();
    g
}

struct User {
    id: i64,
    admin: bool,
}
struct Post {
    user_id: i64,
    private: bool,
}
struct Comment;

struct PostPolicy;
impl Policy<User, Post> for PostPolicy {
    fn view_any(&self, _: &User) -> Decision {
        Decision::Allow
    }
    fn view(&self, user: &User, post: &Post) -> Decision {
        if post.private && post.user_id != user.id {
            Decision::DenyAsNotFound
        } else {
            Decision::Allow
        }
    }
    fn create(&self, _: &User) -> Decision {
        Decision::Allow
    }
    fn update(&self, user: &User, post: &Post) -> Decision {
        Decision::allow_if(user.id == post.user_id)
    }
    fn delete(&self, user: &User, post: &Post) -> Decision {
        if user.id == post.user_id {
            Decision::Allow
        } else {
            Decision::deny_with("only the author can delete this post")
        }
    }
}

const ALICE: User = User {
    id: 1,
    admin: false,
};
const BOB: User = User {
    id: 2,
    admin: false,
};
const ROOT: User = User { id: 3, admin: true };
const ALICES: Post = Post {
    user_id: 1,
    private: false,
};

#[test]
fn deny_by_default() {
    let _g = serial();
    // no policy registered
    assert!(!Gate::allows(&ALICE, Ability::View, &ALICES));
    assert!(matches!(
        Gate::authorize(&ALICE, Ability::View, &ALICES),
        Err(ThulaniError::Forbidden(_))
    ));
    // unknown gate
    assert!(!Gate::can(&ALICE, "launch-rockets"));
    assert!(Gate::check(&ALICE, "launch-rockets").is_err());
}

#[test]
fn policy_methods() {
    let _g = serial();
    Gate::policy(PostPolicy);
    assert!(Gate::has_policy::<User, Post>());
    assert!(!Gate::has_policy::<User, Comment>());

    assert!(Gate::allows(&ALICE, Ability::Update, &ALICES));
    assert!(Gate::denies(&BOB, Ability::Update, &ALICES));
    assert!(Gate::authorize_class::<User, Post>(&BOB, Ability::Create).is_ok());
    assert!(Gate::authorize_class::<User, Post>(&BOB, Ability::ViewAny).is_ok());
    // instance ability without an instance: deny
    assert!(Gate::authorize_class::<User, Post>(&ALICE, Ability::Update).is_err());
    // not implemented: deny
    assert!(Gate::denies(&ALICE, Ability::Restore, &ALICES));
    assert!(Gate::denies(&ALICE, Ability::ForceDelete, &ALICES));

    match Gate::authorize(&BOB, Ability::Delete, &ALICES) {
        Err(ThulaniError::Forbidden(m)) => assert_eq!(m, "only the author can delete this post"),
        other => panic!("{other:?}"),
    }
    let private = Post {
        user_id: 1,
        private: true,
    };
    assert!(matches!(
        Gate::authorize(&BOB, Ability::View, &private),
        Err(ThulaniError::NotFound(_))
    ));
    assert!(Gate::authorize(&ALICE, Ability::View, &private).is_ok());
}

#[test]
fn policy_before_hook() {
    let _g = serial();
    struct AdminFirst;
    impl Policy<User, Post> for AdminFirst {
        fn before(&self, user: &User, _: Ability) -> Option<Decision> {
            user.admin.then_some(Decision::Allow)
        }
    }
    Gate::policy(AdminFirst);
    assert!(Gate::allows(&ROOT, Ability::ForceDelete, &ALICES));
    assert!(Gate::denies(&ALICE, Ability::Update, &ALICES));
}

#[test]
fn gates_and_global_before() {
    let _g = serial();
    Gate::define("view-reports", |u: &User| u.admin);
    Gate::define_for("publish", |u: &User, p: &Post| u.id == p.user_id);
    Gate::define("maintenance", |_: &User| {
        Decision::deny_with("down for maintenance")
    });

    assert!(Gate::can(&ROOT, "view-reports"));
    assert!(!Gate::can(&ALICE, "view-reports"));
    assert!(Gate::can_for(&ALICE, "publish", &ALICES));
    assert!(Gate::check_for(&BOB, "publish", &ALICES).is_err());
    match Gate::check(&ALICE, "maintenance") {
        Err(ThulaniError::Forbidden(m)) => assert_eq!(m, "down for maintenance"),
        other => panic!("{other:?}"),
    }

    // the global hook wins over gates and policies
    Gate::policy(PostPolicy);
    Gate::before(|u: &User, _| if u.admin { Some(true) } else { None });
    Gate::before(|u: &User, ability| (u.id == 2 && ability == "update").then_some(false));
    assert!(Gate::can(&ROOT, "anything-at-all"));
    assert!(Gate::allows(&ROOT, Ability::Restore, &ALICES));
    let bobs = Post {
        user_id: 2,
        private: false,
    };
    assert!(Gate::denies(&BOB, Ability::Update, &bobs)); // banned by the hook
    assert!(Gate::allows(&BOB, Ability::Delete, &bobs));
}

#[test]
fn decision_helpers() {
    assert!(Decision::from(true).is_allowed());
    assert_eq!(Decision::from(false), Decision::Deny(None));
    assert_eq!(Ability::ForceDelete.to_string(), "force_delete");
    assert!(Ability::Create.is_class_level());
    assert!(!Ability::Update.is_class_level());
}
