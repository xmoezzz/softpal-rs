use super::*;
use game_network::{
    fs::Mount, service::AssetReader, vfs::VfsProvider, Directory, Metadata, RemoteStorage,
};
use std::sync::Arc;

struct EmptyGame;

impl VfsProvider for EmptyGame {
    fn kind(&self) -> &'static str {
        "fixture"
    }
    fn read(&self, _: &str) -> game_network::Result<Vec<u8>> {
        Err(game_network::Error::NotFound)
    }
    fn open(&self, _: &str) -> game_network::Result<Arc<dyn AssetReader>> {
        Err(game_network::Error::NotFound)
    }
    fn exists(&self, path: &str) -> bool {
        path.is_empty()
    }
    fn list_dir(&self, _: &str) -> game_network::Result<Vec<String>> {
        Ok(Vec::new())
    }
}

impl RemoteStorage for EmptyGame {
    fn origin(&self) -> &str {
        "fixture://empty/"
    }
    fn metadata(&self, path: &str) -> game_network::Result<Metadata> {
        if !path.is_empty() {
            return Err(game_network::Error::NotFound);
        }
        Ok(Metadata {
            directory: true,
            len: 0,
        })
    }
}

#[test]
fn saves_and_history_survive_resource_remount() {
    let user = std::env::temp_dir().join(format!(
        "pal-user-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let source = Directory::from_provider(Arc::new(EmptyGame)).unwrap();
    let mount = Mount::from_directory(source.clone(), &user).unwrap();
    let first = mount.path().to_owned();
    let mut vm = ScriptRuntime::boot(0x1234, ScriptRuntimeConfig::default());
    vm.vars[3] = 42;
    let snapshot = vm.capture_save_snapshot();
    for slot in [7, 998, 999, -1] {
        vm.write_original_save(&first, slot, &snapshot, Nls::ShiftJis)
            .unwrap();
    }
    vm.input_registered_profile = true;
    vm.history_state.icons.config.secondary_enabled = true;
    vm.capture_history_checkpoint(None);
    vm.flush_history_checkpoints(Some(&ResourceManager::new(&first, Nls::ShiftJis)));
    drop(vm);
    drop(mount);

    let second = Mount::from_directory(source, &user).unwrap();
    assert_ne!(first, second.path());
    assert!(!first.join("save").exists());
    for slot in [7, 998, 999, -1] {
        assert!(user.join(original_save_filename(slot)).is_file());
        let restored = read_runtime_save_snapshot(second.path(), slot).unwrap();
        assert_eq!((restored.pc, restored.vars[3]), (0x1234, 42));
    }
    let manager = ResourceManager::new(second.path(), Nls::ShiftJis);
    let mut fresh = ScriptRuntime::boot(0, ScriptRuntimeConfig::default());
    fresh.stack.push(1);
    assert!(matches!(
        fresh.dispatch_history_navigation(39, Some(&manager), None),
        ExtCallOutcome::Value(1)
    ));
    std::fs::remove_dir_all(user).unwrap();
}
