import { useEffect } from 'react'
import { Link, NavLink } from 'react-router'
import { content, type Language, type PageName } from './content'

const paths: Record<PageName, string> = {
  home: '',
  support: '/support',
  privacy: '/privacy',
  notFound: '',
}

export function Page({
  language,
  name,
}: {
  language: Language
  name: PageName
}) {
  const text = content[language]
  const page = text.pages[name]
  const other = language === 'fr' ? 'en' : 'fr'

  useEffect(() => {
    document.documentElement.lang = language
    document.title = name === 'home' ? 'NurseMate' : `${page.title} | NurseMate`
  }, [language, name, page.title])

  return (
    <>
      <a className="skip-link" href="#main">
        {text.skip}
      </a>
      <header>
        <Link className="brand" to={`/${language}`}>
          NurseMate
        </Link>
        <nav aria-label={text.navigation}>
          <NavLink to={`/${language}/support`}>
            {text.pages.support.title}
          </NavLink>
          <NavLink to={`/${language}/privacy`}>
            {text.pages.privacy.title}
          </NavLink>
          <Link to={`/${other}${paths[name]}`} lang={other} hrefLang={other}>
            {content[other].languageName}
          </Link>
        </nav>
      </header>
      <main id="main" tabIndex={-1}>
        <p className="notice">{text.notice}</p>
        <h1>{page.title}</h1>
        <p className="intro">{page.intro}</p>
        {page.sections.map((section) => (
          <section key={section.title}>
            <h2>{section.title}</h2>
            <p>{section.body}</p>
          </section>
        ))}
      </main>
    </>
  )
}
