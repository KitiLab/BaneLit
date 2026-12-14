import React, { useState } from "react";
import { render } from "react-dom";
import { Item } from "./components/Item.jsx";

function App() {
  const [items, setItems] = useState([
    { id: 1, text: "Test preact/compat", done: false },
    { id: 2, text: "Run JSX without Node", done: true }
  ]);
  const [draft, setDraft] = useState("");
  const [nextId, setNextId] = useState(3);

  function addItem(e) {
    e.preventDefault();
    const text = draft.trim();
    if (!text) return;
    setItems([...items, { id: nextId, text, done: false }]);
    setNextId(nextId + 1);
    setDraft("");
  }

  function toggleItem(id) {
    setItems(items.map((it) => (it.id === id ? { ...it, done: !it.done } : it)));
  }

  function deleteItem(id) {
    setItems(items.filter((it) => it.id !== id));
  }

  const remaining = items.filter((it) => !it.done).length;

  return (
    <div class="card">
      <h1 id="count-heading">React Compat Tasks ({remaining} left)</h1>
      <form class="row" onSubmit={addItem}>
        <input
          id="new-task"
          type="text"
          value={draft}
          onInput={(e) => setDraft(e.target.value)}
          placeholder="Add a task..."
        />
        <button id="add-btn" type="button" onClick={addItem}>Add</button>
      </form>
      <div id="task-list">
        {items.map((it) => (
          <Item key={it.id} item={it} onToggle={toggleItem} onDelete={deleteItem} />
        ))}
      </div>
    </div>
  );
}

render(<App />, document.getElementById("root"));
