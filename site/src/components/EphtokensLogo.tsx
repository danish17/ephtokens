export function EphtokensLogo({ className = "h-9 w-9" }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 100 100"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={className}
      aria-hidden="true"
    >
      <path
        d="M50 7L93 93H7L50 7Z"
        className="fill-[#032D6A] dark:fill-[#1D63DC]"
      />
      <path
        d="M50 7L58.5 93H7L50 7Z"
        className="fill-[#0063F3] dark:fill-[#60A5FA]"
      />
    </svg>
  );
}
