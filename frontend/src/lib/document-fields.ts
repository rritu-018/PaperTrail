export const fieldLabels: Record<string, string> = {
  vendor_name: "Vendor",
  buyer_name: "Buyer",
  document_number: "Document number",
  document_type: "Document type",
  document_date: "Document date",
  due_date: "Due date",
  currency: "Currency",
  subtotal: "Subtotal",
  tax_amount: "Tax",
  total_amount: "Total",
  purchase_order_number: "Purchase order",
  payment_terms: "Payment terms",
  line_items: "Line items",
};

export const fieldOrder = [
  "document_type",
  "vendor_name",
  "buyer_name",
  "document_number",
  "document_date",
  "due_date",
  "currency",
  "subtotal",
  "tax_amount",
  "total_amount",
  "purchase_order_number",
  "payment_terms",
  "line_items",
];

export const editableFields = new Set([
  "vendor_name",
  "buyer_name",
  "document_number",
  "document_type",
  "document_date",
  "due_date",
  "currency",
  "subtotal",
  "tax_amount",
  "total_amount",
  "purchase_order_number",
  "payment_terms",
]);

export const dateFields = new Set(["document_date", "due_date"]);
export const amountFields = new Set(["subtotal", "tax_amount", "total_amount"]);

export const documentTypeOptions = [
  { value: "supplier_invoice", label: "Supplier invoice" },
  { value: "sales_invoice", label: "Sales invoice" },
  { value: "receipt", label: "Receipt" },
  { value: "purchase_order", label: "Purchase order" },
  { value: "credit_note", label: "Credit note" },
  { value: "other", label: "Other" },
  { value: "unknown", label: "Unknown" },
];

export function fieldLabel(key: string) {
  return fieldLabels[key] ?? key.replace(/_/g, " ");
}

export function sortFields<T extends { field_key: string }>(fields: T[]): T[] {
  return [...fields].sort((a, b) => {
    const ai = fieldOrder.indexOf(a.field_key);
    const bi = fieldOrder.indexOf(b.field_key);
    return (ai === -1 ? 99 : ai) - (bi === -1 ? 99 : bi);
  });
}
