import { h } from "preact";

export function FilterBar({ filter, onFilter, sortOrder, onSort }) {
  return h("div", { className: "filters" },
    h("span", { className: "filter-opt" },
      h("input", {
        id: "f-all",
        type: "radio",
        name: "filter",
        checked: filter === "all",
        onChange: () => onFilter("all")
      }),
      h("label", { for: "f-all" }, "All")
    ),
    h("span", { className: "filter-opt" },
      h("input", {
        id: "f-active",
        type: "radio",
        name: "filter",
        checked: filter === "active",
        onChange: () => onFilter("active")
      }),
      h("label", { for: "f-active" }, "Active")
    ),
    h("span", { className: "filter-opt" },
      h("input", {
        id: "f-done",
        type: "radio",
        name: "filter",
        checked: filter === "done",
        onChange: () => onFilter("done")
      }),
      h("label", { for: "f-done" }, "Completed")
    ),
    h("select", {
      id: "sort-select",
      value: sortOrder,
      onChange: (e) => onSort(e.target.value)
    },
      h("option", { value: "asc", selected: sortOrder === "asc" }, "Oldest first"),
      h("option", { value: "desc", selected: sortOrder === "desc" }, "Newest first")
    )
  );
}
