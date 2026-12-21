import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { MemoryRouter } from 'react-router'
import { describe, expect, it } from 'vitest'
import { App } from './app'

function open(path: string) {
  render(
    <MemoryRouter initialEntries={[path]}>
      <App />
    </MemoryRouter>,
  )
}

describe('App', () => {
  it.each([
    ['/', 'Vos soins à domicile, bien organisés'],
    ['/support', 'Assistance'],
    ['/privacy', 'Confidentialité'],
    ['/en/support', 'Support'],
    ['/en/privacy', 'Privacy'],
    ['/en/missing', 'Page not found'],
    ['/missing', 'Page introuvable'],
  ])('shows the right page at %s', (path, heading) => {
    open(path)
    expect(
      screen.getByRole('heading', { level: 1, name: heading }),
    ).toBeVisible()
  })

  it('explains how prescription photos are handled', () => {
    open('/en/privacy')
    expect(
      screen.getByRole('heading', { name: 'Camera and photos' }),
    ).toBeVisible()
    expect(
      screen.getByText(/never saves it to your photo library/),
    ).toBeVisible()
  })

  it('keeps the page when the language changes', async () => {
    open('/fr/privacy')
    await userEvent.click(screen.getByRole('link', { name: 'English' }))
    expect(
      screen.getByRole('heading', { level: 1, name: 'Privacy' }),
    ).toBeVisible()
    expect(document.documentElement.lang).toBe('en')
    expect(document.title).toBe('Privacy | NurseMate')
  })
})
