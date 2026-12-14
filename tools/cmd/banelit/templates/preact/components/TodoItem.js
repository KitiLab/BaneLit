import { h } from "preact";

export function TodoItem({ item, onToggle, onDelete }) {
  return h("div", { className: "item" },
    h("div", { className: "item-left" },
      h("input", {
        id: "chk-" + item.id,
        type: "checkbox",
        checked: item.done,
        onChange: () => onToggle(item.id)
      }),
      h("label", {
        id: "lbl-" + item.id,
        for: "chk-" + item.id,
        className: item.done ? "done" : ""
      }, item.text)
    ),
    h("button", {
      id: "del-" + item.id,
      className: "del-btn",
      onClick: () => onDelete(item.id)
    }, "Delete")
  );
}
