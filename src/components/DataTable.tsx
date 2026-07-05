import type { ReactNode } from "react";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  Pagination,
  PaginationContent,
  PaginationItem,
  PaginationLink,
  PaginationNext,
  PaginationPrevious,
} from "@/components/ui/pagination";
import { cn } from "@/lib/utils";

export interface Column<T> {
  /** 用作 React key；行内通过 cell 渲染 */
  key: string;
  /** 列头内容（可富文本） */
  header: ReactNode;
  /** 单元格渲染器 */
  cell: (row: T) => ReactNode;
  /** 该列单元格附加 class（如 `tabular-num text-right`） */
  className?: string;
}

export interface DataTableProps<T> {
  columns: Column<T>[];
  rows: T[];
  /** 服务端返回的总行数（用于计算总页数） */
  totalCount: number;
  /** 1-based 当前页 */
  page: number;
  pageSize: number;
  onPageChange: (page: number) => void;
  /** 可选：每行 stable key 提取器（默认用 index） */
  getRowKey?: (row: T, idx: number) => string | number;
  emptyMessage?: string;
  className?: string;
}

/**
 * 通用分页表格。
 *
 * - 列定义为外部 prop（`columns`），便于复用。
 * - 使用 shadcn/ui 的 Table + Pagination 组件保持一致视觉。
 * - 分页只显示 [上一页] [当前页] [...] [总页数] [下一页]，避免按钮过多。
 * - 空数据显示 `emptyMessage`。
 */
export function DataTable<T>({
  columns,
  rows,
  totalCount,
  page,
  pageSize,
  onPageChange,
  getRowKey,
  emptyMessage = "暂无数据",
  className,
}: DataTableProps<T>) {
  const totalPages = Math.max(1, Math.ceil(totalCount / pageSize));
  const isEmpty = rows.length === 0;

  // 计算要显示的页码：尽量显示当前页和相邻 1 页，加首尾
  const pageNumbers: number[] = [];
  const showFirst = page > 2;
  const showLast = page < totalPages - 1;
  if (showFirst) pageNumbers.push(1);
  if (page > 1) pageNumbers.push(page - 1);
  pageNumbers.push(page);
  if (page < totalPages) pageNumbers.push(page + 1);
  if (showLast) pageNumbers.push(totalPages);
  // 去重 + 排序
  const uniquePages = Array.from(new Set(pageNumbers)).sort((a, b) => a - b);

  return (
    <div className={cn("flex flex-col gap-3", className)}>
      <div className="border border-border">
        <Table>
          <TableHeader>
            <TableRow>
              {columns.map((col) => (
                <TableHead key={col.key} className={col.className}>
                  {col.header}
                </TableHead>
              ))}
            </TableRow>
          </TableHeader>
          <TableBody>
            {isEmpty ? (
              <TableRow>
                <TableCell
                  colSpan={columns.length}
                  className="text-center text-muted py-8"
                >
                  {emptyMessage}
                </TableCell>
              </TableRow>
            ) : (
              rows.map((row, idx) => (
                <TableRow key={getRowKey ? getRowKey(row, idx) : idx}>
                  {columns.map((col) => (
                    <TableCell key={col.key} className={col.className}>
                      {col.cell(row)}
                    </TableCell>
                  ))}
                </TableRow>
              ))
            )}
          </TableBody>
        </Table>
      </div>

      {totalPages > 1 && (
        <div className="flex items-center justify-between text-sm text-muted">
          <span>
            共 <span className="tabular-num">{totalCount}</span> 条
          </span>
          <Pagination className="mx-0 w-auto">
            <PaginationContent>
              <PaginationItem>
                <PaginationPrevious
                  onClick={(e) => {
                    e.preventDefault();
                    if (page > 1) onPageChange(page - 1);
                  }}
                  aria-disabled={page <= 1}
                  className={cn(
                    page <= 1 && "pointer-events-none opacity-50",
                    "cursor-pointer"
                  )}
                />
              </PaginationItem>
              {uniquePages.map((p) => (
                <PaginationItem key={p}>
                  <PaginationLink
                    onClick={(e) => {
                      e.preventDefault();
                      if (p !== page) onPageChange(p);
                    }}
                    isActive={p === page}
                    className="cursor-pointer"
                  >
                    {p}
                  </PaginationLink>
                </PaginationItem>
              ))}
              <PaginationItem>
                <PaginationNext
                  onClick={(e) => {
                    e.preventDefault();
                    if (page < totalPages) onPageChange(page + 1);
                  }}
                  aria-disabled={page >= totalPages}
                  className={cn(
                    page >= totalPages && "pointer-events-none opacity-50",
                    "cursor-pointer"
                  )}
                />
              </PaginationItem>
            </PaginationContent>
          </Pagination>
        </div>
      )}
    </div>
  );
}

export default DataTable;
