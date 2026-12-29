//! Per-item and task-level rollback coordinator over executor checkpoint adapters.
use neon_executor::{ExecutorError, checkpoint::{FileCheckpoint, FileCheckpointStore, StateCheckpointAdapter}};
use std::{collections::HashMap, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UndoItemKey { pub task_id:String, pub item_id:String }
enum UndoRecord { File(FileCheckpoint), State{target:String,snapshot:Vec<u8>} }

pub struct UndoManager<S:StateCheckpointAdapter> { files:FileCheckpointStore, state:S, records:HashMap<UndoItemKey,Vec<UndoRecord>>, order:Vec<UndoItemKey> }
impl<S:StateCheckpointAdapter> UndoManager<S> {
 pub fn new(files:FileCheckpointStore,state:S)->Self{Self{files,state,records:HashMap::new(),order:Vec::new()}}
 pub fn checkpoint_file(&mut self,task:&str,item:&str,path:impl AsRef<Path>)->Result<String,ExecutorError>{
  let checkpoint=self.files.capture(path)?;let id=checkpoint.id.as_str().to_owned();self.push(UndoItemKey{task_id:task.into(),item_id:item.into()},UndoRecord::File(checkpoint));Ok(id)
 }
 pub fn checkpoint_state(&mut self,task:&str,item:&str,target:&str)->Result<(),ExecutorError>{
  let snapshot=self.state.capture_state(target)?;self.push(UndoItemKey{task_id:task.into(),item_id:item.into()},UndoRecord::State{target:target.into(),snapshot});Ok(())
 }
 fn push(&mut self,key:UndoItemKey,record:UndoRecord){if !self.records.contains_key(&key){self.order.push(key.clone());}self.records.entry(key).or_default().push(record);}
 pub fn undo_item(&mut self,task:&str,item:&str)->Result<bool,ExecutorError>{
  let key=UndoItemKey{task_id:task.into(),item_id:item.into()};let Some(records)=self.records.remove(&key) else{return Ok(false)};
  for record in records.into_iter().rev(){self.restore(record)?;} self.order.retain(|k|k!=&key);Ok(true)
 }
 pub fn undo_task(&mut self,task:&str)->Result<usize,ExecutorError>{
  let keys:Vec<_>=self.order.iter().filter(|k|k.task_id==task).cloned().collect();let mut restored=0;
  for key in keys.into_iter().rev(){if let Some(records)=self.records.remove(&key){for record in records.into_iter().rev(){self.restore(record)?;}restored+=1;}}
  self.order.retain(|k|k.task_id!=task);Ok(restored)
 }
 fn restore(&mut self,record:UndoRecord)->Result<(),ExecutorError>{match record{UndoRecord::File(c)=>self.files.restore(c),UndoRecord::State{target,snapshot}=>self.state.restore_state(&target,&snapshot)}}
}
