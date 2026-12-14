import { h, render } from "preact";
import { useState } from "preact/hooks";
import { TodoItem } from "./components/TodoItem.js";
import { FilterBar } from "./components/FilterBar.js";

function TodoApp() {
  const [items, setItems] = useState([
    { id: 1, text: "Bundle ES modules", done: true },
    { id: 2, text: "Test Preact hooks", done: false }
  ]);
  const [nextId, setNextId] = useState(3);
  const [draft, setDraft] = useState("");
  const [filter, setFilter] = useState("all");
  const [sortOrder, setSortOrder] = useState("asc");

  function addTodo() {
    const t = draft.trim();
    if (!t) return;
    setItems([...items, { id: nextId, text: t, done: false }]);
    setNextId(nextId + 1);
    setDraft("");
    const inp = document.getElementById("todo-input");
    if (inp) inp.value = "";
  }

  function toggleTodo(id) {
    setItems((prev) => prev.map((it) => (it.id === id ? { ...it, done: !it.done } : it)));
  }

  function deleteTodo(id) {
    setItems((prev) => prev.filter((it) => it.id !== id));
  }

  const left = items.filter((it) => !it.done).length;
  let visible = items.filter((it) => {
    if (filter === "active") return !it.done;
    if (filter === "done") return it.done;
    return true;
  });
  if (sortOrder === "desc") visible = [...visible].reverse();

  return h("div", { className: "panel" },
    h("span", { id: "count-badge", className: "badge" }, left + " left"),
    h("h1", null, "BaneLit Preact Todo"),
    h("div", { className: "row" },
      h("input", {
        id: "todo-input",
        className: "text-inp",
        type: "text",
        "aria-label": "New task",
        placeholder: "Add a task...",
        value: draft,
        onInput: (e) => setDraft(e.target.value)
      }),
      h("button", { id: "add-btn", className: "btn", onClick: addTodo }, "Add")
    ),
    h(FilterBar, { filter, onFilter: setFilter, sortOrder, onSort: setSortOrder }),
    h("div", { id: "todo-list" },
      visible.map((it) => h(TodoItem, {
        key: it.id,
        item: it,
        onToggle: toggleTodo,
        onDelete: deleteTodo
      }))
    )
  );
}

render(h(TodoApp, null), document.getElementById("app"));

