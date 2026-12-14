import React from "react";

export function Item({ item, onToggle, onDelete }) {
  return (
    <div class="item" data-id={item.id}>
      <span
        id={`toggle-${item.id}`}
        class={item.done ? "done" : ""}
        onClick={() => onToggle(item.id)}
      >
        {item.text}
      </span>
      <button id={`del-${item.id}`} class="danger" onClick={() => onDelete(item.id)}>
        Delete
      </button>
    </div>
  );
}
