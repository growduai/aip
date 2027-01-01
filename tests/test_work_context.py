"""Exercise the exact model-context query without running a model."""
import json
import sqlite3
import unittest
from pathlib import Path

SQL = (Path(__file__).resolve().parents[1] / "src/app/work_context.sql").read_text()


class WorkContext(unittest.TestCase):
    def test_preview_is_not_delivery(self):
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        db.executescript("""
            CREATE TABLE tasks(task_id, person_id, state, updated_at);
            CREATE TABLE conversations(conversation_id, person_id, status);
            CREATE TABLE conversation_work(task_id, conversation_id, seq, parent_task, parent_goal);
            CREATE TABLE task_steps(task_id, kind, ordinal, status);
            CREATE TABLE reviews(task_id, revision, status);
            CREATE TABLE capability_invocations(task_id, state, response_json, operation, capability_id);
            CREATE TABLE productions(production_id,person_id,source_sha256,capability);
            CREATE TABLE production_stages(production_id,task_id,state,operation,ordinal,stage_id);
            INSERT INTO conversations VALUES ('c','p','active');
            INSERT INTO tasks VALUES ('t','p','ReviewRequired',1);
            INSERT INTO conversation_work VALUES ('t','c',1,NULL,NULL);
            INSERT INTO task_steps VALUES ('t','deliver',2,'pending');
        """)
        db.executescript((Path(__file__).resolve().parents[1] /
                          'migrations/0046_pipeline_delivery.sql').read_text())
        db.executescript("""
            INSERT INTO productions VALUES ('flow','p','hash','aie','export','interactive_html');
            INSERT INTO production_stages VALUES ('flow','t','review','interactive.preview',1,'preview'),
                ('flow',NULL,'pending','interactive.deliver',2,'export');
        """)
        for tid, state, kinds in [
            ('t', 'completed', ['interactive_html', 'interactive_html', '../private']),
            ('t', 'failed', ['video']),
            ('other', 'completed', ['audio']),
        ]:
            body = json.dumps({'artifacts': [{'kind': k, 'path': 'secret'} for k in kinds]})
            db.execute("INSERT INTO capability_invocations(task_id,state,response_json) VALUES (?,?,?)", (tid, state, body))
        db.execute("INSERT INTO capability_invocations(task_id,state,response_json) VALUES ('t','completed','invalid')")
        raw, = db.execute(SQL, ('c', 'p')).fetchone()
        self.assertEqual(json.loads(raw)['pipeline_output'], {'expected': 'interactive_html', 'recorded': 0})
        self.assertNotIn('secret', raw)
        self.assertEqual(json.loads(raw)['generated_kinds'], ['interactive_html'])
        self.assertEqual(json.loads(raw)['delivery_step'], 'pending')
        self.assertIsNone(db.execute(SQL, ('c', 'other')).fetchone())
        db.execute("UPDATE task_steps SET status='done'")
        self.assertEqual(json.loads(db.execute(SQL, ('c', 'p')).fetchone()[0])['delivery_step'], 'done')

        db.executescript("""
            UPDATE production_stages SET state='completed';
            UPDATE production_stages SET task_id='final' WHERE stage_id='export';
            INSERT INTO tasks VALUES ('final','p','Completed',2);
            INSERT INTO conversation_work VALUES ('final','c',1,'t',NULL);
            INSERT INTO task_steps VALUES ('final','deliver',2,'done');
            INSERT INTO capability_invocations VALUES ('final','completed',
                '{"artifacts":[{"kind":"interactive_html"}]}','interactive.preview','aie');
        """)
        def recorded():
            return json.loads(db.execute(SQL, ('c','p')).fetchone()[0])['pipeline_output']['recorded']
        self.assertEqual(recorded(), 0)
        db.execute("UPDATE capability_invocations SET operation='interactive.deliver' WHERE task_id='final'")
        self.assertEqual(recorded(), 1)


if __name__ == '__main__':
    unittest.main()
